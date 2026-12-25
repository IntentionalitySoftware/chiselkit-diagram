export type Direction = "TB" | "BT" | "LR" | "RL"
export type Shape = "rect" | "round" | "diamond"

/** Sizes are CSS px. Leave them out to use the built-in fixed-width text metrics. */
export type NodeInput = { id: string; label?: string; shape?: Shape; group?: string | null; width?: number; height?: number }
export type EdgeInput = { id: string; from: string; to: string; label?: string; labelWidth?: number; labelHeight?: number }
export type Group = { id: string; label: string }
export type GraphInput = { direction?: Direction; nodes: NodeInput[]; edges?: EdgeInput[]; groups?: Group[] }

export type Node = Required<NodeInput>
export type Edge = Required<EdgeInput>
export type Graph = { direction: Direction; nodes: Node[]; edges: Edge[]; groups: Group[] }

/** A box by its centre. */
export type Box = { x: number; y: number; width: number; height: number }
/** An orthogonal path from source to target, and the box its label occupies. */
export type Route = { points: [number, number][]; label: Box | null }
export type Scene = { nodes: (Box & { id: string })[]; edges: (Route & { id: string })[]; groups: (Box & { id: string })[] }
export type Document = { format: "chiselkit.diagram/1"; tx: number; digest: string; graph: Graph; scene: Scene }

export type Edit =
  | { op: "addNode"; node: NodeInput }
  | { op: "updateNode"; id: string; label?: string; shape?: Shape; width?: number; height?: number }
  | { op: "removeNode"; id: string }
  | { op: "addEdge"; edge: EdgeInput }
  | { op: "updateEdge"; id: string; label?: string; labelWidth?: number; labelHeight?: number; from?: string; to?: string }
  | { op: "removeEdge"; id: string }
  | { op: "splitEdge"; edge: string; node: NodeInput; newEdge: { id: string; label?: string } }

/** `before` is null for an added item, `after` for a removed one; `index` is its place in the document. */
export type Change<T> = { id: string; index?: number; before: T | null; after: T | null }
export type ChangeSet = {
  kind: "edit" | "undo" | "relayout"
  baseTx: number
  tx: number
  baseDigest: string
  digest: string
  graph: { nodes: Change<Node>[]; edges: Change<Edge>[] }
  scene: { nodes: Change<Box>[]; edges: Change<Route>[]; groups: Change<Box>[] }
  summary: {
    movedNodes: string[]
    /** Moved nodes the edit neither named nor connected. */
    movedUnrelatedNodes: string[]
    reroutedEdges: string[]
    /** Rerouted edges that did not have to change: not edited, and neither box moved. */
    reroutedUnrelatedEdges: string[]
    movedLabels: string[]
    resizedGroups: string[]
    crossingsBefore: number
    crossingsAfter: number
  }
}

export type Code =
  | "BadRequest"
  | "InvalidDocument"
  | "NotFound"
  | "InvalidEdit"
  | "Conflict"
  | "LayoutUnsatisfied"
  | "WorkLimit"
  | "TooLarge"
  /** The WebAssembly instance trapped and was discarded. The only retryable code. */
  | "EngineUnavailable"
export type Outcome<T> = { ok: true; value: T } | { ok: false; code: Code; message: string; details?: Record<string, unknown> }

export interface Diagram {
  /** Any request, as the response's exact JSON text. */
  raw(request: { op: string; [field: string]: unknown }): string
  /** Lays the graph out, or, given a scene, takes that geometry over unchanged once it passes every check. */
  create(graph: GraphInput, scene?: Scene): Outcome<{ document: Document }>
  verify(document: Document): Outcome<{ tx: number; digest: string }>
  preview(document: Document, edits: Edit[], baseTx?: number): Outcome<{ changes: ChangeSet }>
  apply(document: Document, edits: Edit[], baseTx?: number): Outcome<{ document: Document; changes: ChangeSet }>
  undo(document: Document, changes: ChangeSet, baseTx?: number): Outcome<{ document: Document; changes: ChangeSet }>
  replay(document: Document, changes: ChangeSet): Outcome<{ document: Document }>
  relayout(document: Document, baseTx?: number): Outcome<{ document: Document; changes: ChangeSet }>
  /** Bytes of WebAssembly memory held by the current instance. */
  memory(): number
}
export function open(module: WebAssembly.Module): Diagram
