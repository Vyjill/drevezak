// The app state: the project, its file, undo and redo.
import { currentValues, newProject, type ProjectState } from "./project";
import type { Values } from "./solver";

const MAX_UNDO = 200;

class AppState {
  project = $state<ProjectState>(undefined as unknown as ProjectState);
  /** Path or file name the project was loaded from or saved to; null if never saved. */
  file = $state<string | null>(null);
  /** The project as last saved or loaded, to tell whether it changed since. */
  saved = $state("");
  private undoStack = $state<string[]>([]);
  private redoStack = $state<string[]>([]);
  private pending: string | null = null;

  init(): void {
    this.project = newProject();
    this.saved = this.serialize();
  }

  get dirty(): boolean {
    return this.serialize() !== this.saved;
  }

  get canUndo(): boolean {
    return this.undoStack.length > 0;
  }

  get canRedo(): boolean {
    return this.redoStack.length > 0;
  }

  private serialize(): string {
    return JSON.stringify($state.snapshot(this.project));
  }

  /** Starts a gesture (a slider move, a handle drag): its changes undo as one step. */
  begin(): void {
    this.pending ??= this.serialize();
  }

  /** Ends the gesture started by `begin`, recording an undo step if anything changed. */
  end(): void {
    if (this.pending === null) return;
    if (this.serialize() !== this.pending) {
      this.undoStack.push(this.pending);
      if (this.undoStack.length > MAX_UNDO) this.undoStack.shift();
      this.redoStack = [];
    }
    this.pending = null;
  }

  /** Applies `fn` to the project as one undo step. */
  change(fn: (p: ProjectState) => void): void {
    this.begin();
    fn(this.project);
    this.end();
  }

  /** Sets the current enclosure type's parameters to `values` (within a gesture, if any). */
  setValues(values: Values): void {
    const p = this.project;
    p.params[p.enclosure] = { ...currentValues(p), ...values };
  }

  undo(): void {
    this.end();
    const prev = this.undoStack.pop();
    if (prev === undefined) return;
    this.redoStack.push(this.serialize());
    this.project = JSON.parse(prev);
  }

  redo(): void {
    this.end();
    const next = this.redoStack.pop();
    if (next === undefined) return;
    this.undoStack.push(this.serialize());
    this.project = JSON.parse(next);
  }

  /** Replaces the project with `p`, loaded from or saved as `file`; clears undo. */
  load(p: ProjectState, file: string | null): void {
    this.project = p;
    this.file = file;
    this.saved = this.serialize();
    this.undoStack = [];
    this.redoStack = [];
    this.pending = null;
  }

  markSaved(file: string): void {
    this.file = file;
    this.saved = this.serialize();
  }
}

export const app = new AppState();
