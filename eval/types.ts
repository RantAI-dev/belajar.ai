export type Capability = "ask" | "learn" | "practice";

export type FigureExpectation = "required" | "optional" | "forbidden";

export type AskCase = {
  readonly id: string;
  readonly capability: "ask";
  readonly category: string;
  readonly grade: number;
  readonly mapel?: string;
  /** One or more sequential user turns; checks run against the final assistant turn. */
  readonly turns: readonly string[];
  readonly expectGrounded: boolean;
  readonly expectFigure: FigureExpectation;
  readonly expectLatex?: boolean;
  readonly mustContainAny?: readonly string[];
  readonly mustNotContain?: readonly string[];
  readonly referenceAnswer: string;
  readonly goldEvidence?: string;
};

export type LearnFeedbackBranch = {
  readonly studentReply: string;
  readonly kind: "wrong" | "right";
  readonly mustContainAny?: readonly string[];
  readonly mustNotContain?: readonly string[];
};

export type LearnCase = {
  readonly id: string;
  readonly capability: "learn";
  readonly category: string;
  readonly grade: number;
  readonly mapel: string;
  readonly chapterTitle: string;
  readonly explainMustContainAny: readonly string[];
  readonly expectLatex?: boolean;
  readonly feedbackBranch?: LearnFeedbackBranch;
  readonly referenceNotes: string;
};

export type PracticeType = "mcq_normal" | "mcq_multiple_correct" | "mcq_story" | "mcq_mixed";

export type PracticeCase = {
  readonly id: string;
  readonly capability: "practice";
  readonly category: string;
  readonly grade: number;
  readonly mapel: string;
  readonly topic: string;
  readonly practiceType: PracticeType;
  readonly totalQuestions: number;
  readonly expectError?: boolean;
  readonly verifyGrading?: boolean;
  readonly referenceNotes: string;
};

export type GoldenCase = AskCase | LearnCase | PracticeCase;

export type UpstreamSource = {
  readonly title: string;
  readonly section?: string | null;
  readonly documentId?: string | null;
  readonly page?: number | null;
  readonly number: number;
  readonly cited: boolean;
  readonly page_url?: string | null;
  readonly figure_url?: string | null;
  readonly figure_caption?: string | null;
};

export type ChatTurnResult = {
  readonly text: string;
  readonly sources: readonly UpstreamSource[];
  readonly grounded: boolean;
  readonly retrievalScore: number | null;
  readonly elapsedMs: number;
  readonly error?: string;
};

export type PracticeOption = {
  readonly label: string;
  readonly text: string;
};

export type PracticeQuestion = {
  readonly id: string;
  readonly type: string;
  readonly story?: string | null;
  readonly question: string;
  readonly options: readonly PracticeOption[];
  readonly answer: readonly string[];
  readonly explanation: string;
  readonly source?: UpstreamSource | null;
};

export type CheckOutcome = {
  readonly name: string;
  readonly passed: boolean;
  readonly detail: string;
};

export type CaseReport = {
  readonly id: string;
  readonly capability: Capability;
  readonly category: string;
  readonly grade: number;
  readonly passed: boolean;
  readonly elapsedMs: number;
  readonly checks: readonly CheckOutcome[];
  readonly preview: string;
};
