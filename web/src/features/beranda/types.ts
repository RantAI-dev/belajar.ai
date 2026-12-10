import type { MascotAccessory, Mission } from "../../ui";
import type { HeroMood } from "./mascotMood";

export type ContinueLesson = {
  readonly subjectId: string;
  readonly chapterTitle: string;
  /** 0-based index of the step the student is on. */
  readonly step: number;
  readonly totalSteps: number;
  readonly href: string;
};

export type SubjectProgress = {
  readonly subjectId: string;
  readonly name?: string;
  readonly progressLabel: string;
  /** 0..100 */
  readonly progress: number;
  readonly href: string;
};

export type BerandaView = {
  readonly studentName: string;
  readonly level: number;
  readonly levelTitle: string;
  readonly stars: number;
  readonly lifetimeStars: number;
  readonly streakDays: number;
  readonly streakShields: number;
  readonly dailySweepCompleted: boolean;
  /** The hero mascot's face and line, from today's missions and the streak. */
  readonly mood: HeroMood;
  readonly equippedAccessory?: MascotAccessory;
  readonly missions: readonly Mission[];
  readonly continueLesson: ContinueLesson | null;
  readonly subjects: readonly SubjectProgress[];
};
