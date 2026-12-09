# Sprite Designer

![Sprite Designer screenshot](readme_media/screen.png)

Sprite Designer is a Tauri desktop app for generating and editing sprite images with OpenRouter models.

## Quick start

1. Install dependencies:
   ```bash
   pnpm install
   ```
2. Create `.env` at the repository root with:
   ```bash
   OPENROUTER_API_KEY=your_key_here
   ```
3. Launch the app:
   ```bash
   pnpm tauri dev
   ```

## OpenRouter env vars

Only `OPENROUTER_API_KEY` is required.

These are optional and have built-in defaults:
- `OPENROUTER_TITLE` defaults to `Sprite Designer`
- `OPENROUTER_MODEL` defaults to `google/gemini-nano-banana-3`

When launched from the repository, the Rust backend loads the root `.env`. Outside the repository, supply the OpenRouter settings through the process environment. Existing process variables take precedence. Restart the app after changing the file.

Sprite generation and sprite edits request transparent backgrounds. The app saves the model’s PNG directly and copies it on export, preserving the returned alpha.

Enter the number of frames for a sprite sheet. The app chooses a compact grid, asks the model to leave trailing cells transparent, and plays only the requested frames. Older sheets retain their saved grid for playback and editing. Attach a seed image for visual input or a style reference for the rendering technique. Editing starts from the selected result. For a saved edit, choose **Retry from original** to reopen its prompt and edit its immediate source again.
