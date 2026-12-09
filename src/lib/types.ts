import type { Child, Project, ProjectSummary, Resolution } from "../types";

export type AppTab = "generate" | "edit" | "preview" | "export";
export type SelectionChildId = string | null | "<new>";

export interface GenerateDraft {
  name: string;
  spriteMode: boolean;
  frameCount: number;
  objectDescription: string;
  style: string;
  promptText: string;
  resolution: Resolution;
  imagePriorDataUrl?: string;
  styleReferenceDataUrl?: string;
}

export interface EditDraft {
  styleReferenceDataUrl?: string;
  editPrompt: string;
}

export interface ChildResult {
  project: ProjectSummary;
  child: Child;
}

export interface GenerateRequest {
  projectId?: string;
  name?: string;
  spriteMode: boolean;
  frameCount?: number;
  objectDescription?: string;
  style?: string;
  promptText?: string;
  resolution: Resolution;
  imagePriorDataUrl?: string;
  styleReferenceDataUrl?: string;
}

export interface EditRequest {
  projectId: string;
  baseChildId: string;
  name?: string;
  editPrompt: string;
  resolution?: Resolution;
  baseImageDataUrl?: string;
  styleReferenceDataUrl?: string;
  baseImagePath?: string;
}

export interface ProjectRecord extends Project {}
