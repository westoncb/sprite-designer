use std::path::Path;

use chrono::Utc;
use image::GenericImageView;
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    models::{
        Child, ChildInputs, ChildMode, ChildOutputs, ChildResult, ChildType, EditRequest,
        GenerateRequest, OpenRouterSnapshot, Project, ProjectSummary, Resolution,
    },
    openrouter::GenerateImageRequest,
    prompt,
    sprite_sheet::SpriteLayout,
    storage, AppState,
};

#[tauri::command]
pub fn list_projects(app: AppHandle) -> Result<Vec<ProjectSummary>, String> {
    wrap_cmd(|| {
        let projects = storage::list_project_records(&app)?
            .into_iter()
            .map(|record| record.to_summary())
            .collect();
        Ok(projects)
    })
}

#[tauri::command]
pub fn get_project(app: AppHandle, project_id: String) -> Result<Project, String> {
    wrap_cmd(|| storage::load_project(&app, &project_id))
}

#[tauri::command]
pub fn create_project(
    app: AppHandle,
    optional_name: Option<String>,
) -> Result<ProjectSummary, String> {
    wrap_cmd(|| {
        let record = storage::create_project_record(&app, optional_name)?;
        Ok(record.to_summary())
    })
}

#[tauri::command]
pub fn delete_project(app: AppHandle, project_id: String) -> Result<(), String> {
    wrap_cmd(|| storage::delete_project(&app, &project_id))
}

#[tauri::command]
pub async fn export_image_to_path(
    source_image_path: String,
    destination_path: String,
) -> Result<String, String> {
    wrap_cmd_async(async move {
        let source_path = std::path::PathBuf::from(source_image_path);
        let destination_path = std::path::PathBuf::from(destination_path);

        tauri::async_runtime::spawn_blocking(move || {
            storage::export_image_to_path(&source_path, &destination_path)
        })
        .await
        .map_err(|error| AppError::msg(format!("failed to join export task: {error}")))?
    })
    .await
}

#[tauri::command]
pub async fn generate_image(
    app: AppHandle,
    state: State<'_, AppState>,
    req: GenerateRequest,
) -> Result<ChildResult, String> {
    wrap_cmd_async(async {
        let layout = validate_generate_request(&req)?;

        for data_url in [
            &req.layout_guide_data_url,
            &req.image_prior_data_url,
            &req.style_reference_data_url,
        ]
        .into_iter()
        .flatten()
        {
            storage::validate_data_url(data_url)?;
        }

        let mut project_record = if let Some(project_id) = req.project_id.as_deref() {
            storage::load_project_record(&app, project_id)?
        } else {
            storage::create_project_record(&app, Some(default_project_name(layout)))?
        };

        if let Some(name) = req.name.as_ref().and_then(|value| non_empty(value)) {
            project_record =
                storage::update_project_name(&app, &project_record.id, Some(name.to_string()))?;
        }

        let child_name = storage::next_child_name(&app, &project_record.id, ChildType::Generate)?;

        let (mode, prompt_text, aspect_ratio) = if let Some(layout) = layout {
            (
                ChildMode::Sprite,
                prompt::build_sprite_prompt(&req, layout)?,
                Some(prompt::choose_aspect_ratio(layout.cols, layout.rows).to_string()),
            )
        } else {
            (ChildMode::Normal, prompt::build_normal_prompt(&req)?, None)
        };

        let layout_guide = match (req.layout_guide_data_url, layout) {
            (Some(guide), _) => Some(guide),
            (None, Some(layout)) => {
                Some(layout.guide_data_url(resolution_long_edge(req.resolution))?)
            }
            (None, None) => None,
        };
        let openrouter_response = state
            .openrouter
            .generate_image(GenerateImageRequest {
                prompt: prompt_text,
                layout_guide_data_url: layout_guide,
                image_data_url: req.image_prior_data_url.clone(),
                style_reference_data_url: req.style_reference_data_url.clone(),
                aspect_ratio,
                transparent_background: req.sprite_mode,
                resolution: req.resolution,
            })
            .await?;

        let chosen_data_urls =
            choose_best_images_for_resolution(&openrouter_response.image_data_urls, req.resolution);
        let child_id = Uuid::new_v4().to_string();
        let mut image_paths = Vec::new();
        for (index, data_url) in chosen_data_urls.iter().enumerate() {
            let image_path =
                storage::write_output_image(&app, &project_record.id, &child_id, index, data_url)?;
            image_paths.push(image_path);
        }

        let child = Child {
            id: child_id,
            project_id: project_record.id.clone(),
            r#type: ChildType::Generate,
            name: child_name,
            created_at: Utc::now(),
            mode,
            inputs: ChildInputs {
                frame_count: layout.map(|grid| grid.frames),
                rows: layout.map(|grid| grid.rows),
                cols: layout.map(|grid| grid.cols),
                object_description: req.object_description.clone(),
                style: req.style.clone(),
                camera_angle: None,
                prompt_text: req.prompt_text.clone(),
                edit_prompt: None,
                base_child_id: None,
                resolution: Some(req.resolution),
                image_prior_data_url: req.image_prior_data_url,
                style_reference_data_url: req.style_reference_data_url,
                base_image_path: None,
            },
            openrouter: OpenRouterSnapshot {
                model: openrouter_response.model,
                payload: openrouter_response.sanitized_payload,
            },
            outputs: ChildOutputs {
                text: openrouter_response.text,
                image_paths: image_paths.clone(),
                primary_image_path: image_paths.first().cloned(),
                completion: openrouter_response.completion,
            },
        };

        storage::append_child(&app, &project_record.id, &child)?;
        project_record = storage::load_project_record(&app, &project_record.id)?;

        Ok(ChildResult {
            project: project_record.to_summary(),
            child,
        })
    })
    .await
}

#[tauri::command]
pub async fn edit_image(
    app: AppHandle,
    state: State<'_, AppState>,
    req: EditRequest,
) -> Result<ChildResult, String> {
    wrap_cmd_async(async {
        if let Some(url) = &req.style_reference_data_url {
            storage::validate_data_url(url)?;
        }
        let base_child = storage::load_child(&app, &req.project_id, &req.base_child_id)?;
        let inherited_rows = base_child.inputs.rows;
        let inherited_cols = base_child.inputs.cols;
        let is_sprite_sheet_edit = matches!(base_child.mode, ChildMode::Sprite)
            || matches!(
                (inherited_rows, inherited_cols),
                (Some(rows), Some(cols)) if rows > 0 && cols > 0 && (rows > 1 || cols > 1)
            );
        let layout = match (is_sprite_sheet_edit, inherited_rows, inherited_cols) {
            (true, Some(rows), Some(cols)) => Some(SpriteLayout::from_saved_grid(
                rows,
                cols,
                base_child.inputs.frame_count,
            )?),
            _ => None,
        };
        let mut edit_prompt = prompt::build_edit_prompt(&req.edit_prompt, is_sprite_sheet_edit)?;
        if let Some(layout) = layout {
            edit_prompt.push('\n');
            edit_prompt.push_str(&layout.instructions());
        }

        let mut project_record = storage::load_project_record(&app, &req.project_id)?;
        if let Some(name) = req.name.as_ref().and_then(|value| non_empty(value)) {
            project_record =
                storage::update_project_name(&app, &project_record.id, Some(name.to_string()))?;
        }

        let base_image_path = req
            .base_image_path
            .clone()
            .or_else(|| base_child.outputs.primary_image_path.clone())
            .ok_or_else(|| AppError::msg("No base image path found for edit request"))?;

        let base_image_data_url = if let Some(data_url) = req.base_image_data_url.as_ref() {
            storage::validate_data_url(data_url)?;
            data_url.clone()
        } else {
            storage::read_image_path_as_data_url(Path::new(&base_image_path))?
        };

        let openrouter_response = state
            .openrouter
            .generate_image(GenerateImageRequest {
                prompt: edit_prompt,
                layout_guide_data_url: None,
                image_data_url: Some(base_image_data_url),
                style_reference_data_url: req.style_reference_data_url.clone(),
                aspect_ratio: None,
                transparent_background: is_sprite_sheet_edit,
                resolution: req.resolution.unwrap_or(Resolution::OneK),
            })
            .await?;

        let chosen_resolution = req.resolution.unwrap_or(Resolution::OneK);
        let chosen_data_urls = choose_best_images_for_resolution(
            &openrouter_response.image_data_urls,
            chosen_resolution,
        );
        let child_mode = if is_sprite_sheet_edit {
            ChildMode::Sprite
        } else {
            ChildMode::Edit
        };
        let child_id = Uuid::new_v4().to_string();
        let child_name = storage::next_child_name(&app, &project_record.id, ChildType::Edit)?;
        let mut image_paths = Vec::new();
        for (index, data_url) in chosen_data_urls.iter().enumerate() {
            let image_path =
                storage::write_output_image(&app, &project_record.id, &child_id, index, data_url)?;
            image_paths.push(image_path);
        }

        let child = Child {
            id: child_id,
            project_id: project_record.id.clone(),
            r#type: ChildType::Edit,
            name: child_name,
            created_at: Utc::now(),
            mode: child_mode,
            inputs: ChildInputs {
                frame_count: layout.map(|grid| grid.frames),
                rows: if is_sprite_sheet_edit {
                    inherited_rows
                } else {
                    None
                },
                cols: if is_sprite_sheet_edit {
                    inherited_cols
                } else {
                    None
                },
                object_description: if is_sprite_sheet_edit {
                    base_child.inputs.object_description.clone()
                } else {
                    None
                },
                style: if is_sprite_sheet_edit {
                    base_child.inputs.style.clone()
                } else {
                    None
                },
                camera_angle: if is_sprite_sheet_edit {
                    base_child.inputs.camera_angle.clone()
                } else {
                    None
                },
                prompt_text: if is_sprite_sheet_edit {
                    base_child.inputs.prompt_text.clone()
                } else {
                    None
                },
                edit_prompt: Some(req.edit_prompt.clone()),
                base_child_id: Some(req.base_child_id.clone()),
                resolution: Some(chosen_resolution),
                image_prior_data_url: None,
                style_reference_data_url: req.style_reference_data_url,
                base_image_path: Some(base_image_path),
            },
            openrouter: OpenRouterSnapshot {
                model: openrouter_response.model,
                payload: openrouter_response.sanitized_payload,
            },
            outputs: ChildOutputs {
                text: openrouter_response.text,
                image_paths: image_paths.clone(),
                primary_image_path: image_paths.first().cloned(),
                completion: openrouter_response.completion,
            },
        };

        storage::append_child(&app, &project_record.id, &child)?;
        project_record = storage::load_project_record(&app, &project_record.id)?;

        Ok(ChildResult {
            project: project_record.to_summary(),
            child,
        })
    })
    .await
}

fn validate_generate_request(req: &GenerateRequest) -> AppResult<Option<SpriteLayout>> {
    if req.sprite_mode {
        if non_empty_opt(req.object_description.as_deref()).is_none() {
            return Err(AppError::msg(
                "objectDescription is required in sprite mode",
            ));
        }
        if non_empty_opt(req.style.as_deref()).is_none() && req.style_reference_data_url.is_none() {
            return Err(AppError::msg(
                "a style description or style reference is required in sprite mode",
            ));
        }
        let layout = match (req.rows, req.cols, req.frame_count) {
            // Older clients submit a grid instead of a frame count.
            (Some(rows), Some(cols), count) => SpriteLayout::from_saved_grid(rows, cols, count)?,
            (None, None, Some(count)) => SpriteLayout::for_frames(count)?,
            _ => return Err(AppError::msg("Frame count is required in sprite mode.")),
        };
        return Ok(Some(layout));
    }
    if non_empty_opt(req.prompt_text.as_deref()).is_none() {
        return Err(AppError::msg(
            "promptText is required when spriteMode=false",
        ));
    }
    Ok(None)
}

fn default_project_name(layout: Option<SpriteLayout>) -> String {
    let date = Utc::now().format("%m-%d-%Y");
    if let Some(layout) = layout {
        format!("sprite-{}f-{date}", layout.frames)
    } else {
        format!("art-{date}")
    }
}

fn non_empty_opt(value: Option<&str>) -> Option<&str> {
    value.filter(|v| !v.trim().is_empty())
}

fn non_empty(value: &str) -> Option<&str> {
    if value.trim().is_empty() {
        None
    } else {
        Some(value.trim())
    }
}

fn wrap_cmd<T, F>(f: F) -> Result<T, String>
where
    F: FnOnce() -> AppResult<T>,
{
    f().map_err(|error| error.to_string())
}

async fn wrap_cmd_async<T, F>(f: F) -> Result<T, String>
where
    F: std::future::Future<Output = AppResult<T>>,
{
    f.await.map_err(|error| error.to_string())
}

fn choose_best_images_for_resolution(data_urls: &[String], resolution: Resolution) -> Vec<String> {
    if data_urls.len() <= 1 {
        return data_urls.to_vec();
    }

    let target_long_edge = resolution_long_edge(resolution);
    let mut ranked: Vec<(usize, u32, u32, u64)> = Vec::new();

    for (index, data_url) in data_urls.iter().enumerate() {
        let parsed = match storage::parse_data_url(data_url) {
            Ok(parsed) => parsed,
            Err(_) => continue,
        };
        let image = match image::load_from_memory(&parsed.bytes) {
            Ok(image) => image,
            Err(_) => continue,
        };
        let (width, height) = image.dimensions();
        let long_edge = width.max(height);
        let area = width as u64 * height as u64;
        ranked.push((index, width, height, area));
        if long_edge == target_long_edge {
            return vec![data_url.clone()];
        }
    }

    if ranked.is_empty() {
        return vec![data_urls[0].clone()];
    }

    ranked.sort_by(|a, b| {
        let a_long_edge = a.1.max(a.2);
        let b_long_edge = b.1.max(b.2);
        let a_distance = a_long_edge.abs_diff(target_long_edge);
        let b_distance = b_long_edge.abs_diff(target_long_edge);

        a_distance
            .cmp(&b_distance)
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| a.0.cmp(&b.0))
    });

    let best = ranked[0].0;
    vec![data_urls[best].clone()]
}

fn resolution_long_edge(resolution: Resolution) -> u32 {
    match resolution {
        Resolution::OneK => 1024,
        Resolution::TwoK => 2048,
        Resolution::FourK => 4096,
    }
}
