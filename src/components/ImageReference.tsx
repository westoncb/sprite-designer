import React from "react";
import { asErrorMessage } from "../lib/format";
import { readFileAsDataUrl } from "../lib/grid";

interface ImageReferenceProps {
  label: string;
  image?: string;
  onChange: (image?: string) => void;
}

export function ImageReference({ label, image, onChange }: ImageReferenceProps) {
  const input = React.useRef<HTMLInputElement>(null);
  const [error, setError] = React.useState("");
  const uploadVersion = React.useRef(0);
  React.useEffect(() => () => { uploadVersion.current++; }, []);

  async function upload(event: React.ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    const version = ++uploadVersion.current;
    if (!/^image\/(png|jpeg|webp)$/.test(file.type)) {
      setError("Choose a PNG, JPEG, or WebP image.");
      return;
    }
    setError("");
    try {
      const dataUrl = await readFileAsDataUrl(file);
      if (version === uploadVersion.current) onChange(dataUrl);
    } catch (err) {
      if (version === uploadVersion.current) setError(asErrorMessage(err));
    }
  }

  return (
    <details className="image-prior-panel">
      <summary className="seed-panel-toggle">
        <span className="seed-panel-title">{label}</span>
        <span className="seed-panel-summary">{image ? "Attached" : "Optional"}</span>
        <span aria-hidden="true" className="seed-panel-chevron">▾</span>
      </summary>
      <button aria-label={`${image ? "Replace" : "Choose"} ${label.toLowerCase()}`}
        className="image-dropzone" onClick={() => input.current?.click()} type="button">
        {image ? <img src={image} alt={label} /> : <span className="muted">Choose image…</span>}
      </button>
      <input className="hidden-file-input" type="file" accept="image/png,image/jpeg,image/webp"
        onChange={upload} ref={input} />
      {image && <button type="button" onClick={() => {
        uploadVersion.current++;
        setError("");
        onChange(undefined);
      }}>Remove {label.toLowerCase()}</button>}
      {error && <p className="error-banner">{error}</p>}
    </details>
  );
}
