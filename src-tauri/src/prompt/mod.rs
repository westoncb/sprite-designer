use crate::{
    error::{AppError, AppResult},
    models::GenerateRequest,
    sprite_sheet::SpriteLayout,
};

const SUPPORTED_ASPECT_RATIOS: [(&str, f64); 7] = [
    ("1:1", 1.0),
    ("4:3", 4.0 / 3.0),
    ("3:4", 3.0 / 4.0),
    ("16:9", 16.0 / 9.0),
    ("9:16", 9.0 / 16.0),
    ("3:2", 3.0 / 2.0),
    ("2:3", 2.0 / 3.0),
];

pub fn build_sprite_prompt(request: &GenerateRequest, layout: SpriteLayout) -> AppResult<String> {
    let object_description = request
        .object_description
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| AppError::msg("objectDescription is required in sprite mode"))?;
    let style = request
        .style
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or("Use the attached style reference.");
    let sheet = layout.instructions();
    Ok(format!(
        "Sprite Sheet Spec\n{sheet}\nSubject: {object_description}\nStyle: {style}\nAlignment rules: consistent scale, same baseline, consistent proportions, consistent lighting, even padding\nBackground: transparent PNG with native alpha in all empty space between and around frames\nConstraints: no text, no borders, no watermark. Generate one image file only."
    ))
}

pub fn build_normal_prompt(request: &GenerateRequest) -> AppResult<String> {
    let prompt = request
        .prompt_text
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| AppError::msg("promptText is required when spriteMode=false"))?;

    Ok(prompt.to_string())
}

pub fn build_edit_prompt(edit_prompt: &str, sprite: bool) -> AppResult<String> {
    let trimmed = edit_prompt.trim();
    if trimmed.is_empty() {
        return Err(AppError::msg("editPrompt is required"));
    }

    let mut prompt = format!(
        "{trimmed}\n\nApply the requested changes wherever they are called for. Preserve details the user did not ask to change."
    );
    if sprite {
        prompt.push_str(
            "\nFor a sheet-wide change, apply it consistently across all frames. Unless the request specifies otherwise, preserve frame count, order, cell positions, alignment and transparent background. Return one PNG.",
        );
    }
    Ok(prompt)
}

pub fn choose_aspect_ratio(cols: u32, rows: u32) -> &'static str {
    if rows == 0 || cols == 0 {
        return "1:1";
    }

    let target = cols as f64 / rows as f64;
    SUPPORTED_ASPECT_RATIOS
        .iter()
        .min_by(|(_, a), (_, b)| {
            let da = (target - *a).abs();
            let db = (target - *b).abs();
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(ratio, _)| *ratio)
        .unwrap_or("1:1")
}
