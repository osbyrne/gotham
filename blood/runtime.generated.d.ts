declare const runtime: {
  memory: { readonly buffer: ArrayBuffer };
  blood_alloc(bytes: number, alignment: number): number;
  blood_free(pointer: number, bytes: number): void;
  positionEvents(pointer: number, count: number): number;
  uncovered(start: number, end: number, pointer: number, count: number): number;
  sleepSpans(
    start: number,
    end: number,
    bed: number,
    wake: number,
    pointer: number,
    count: number,
  ): number;
  activityWindows(days: number, pointer: number, count: number): number;
  mealPatterns(pointer: number, count: number): number;
  mealBucket(minute: number): number;
  inWindow(minute: number, start: number, end: number): number;
  sampleAllowed(pointer: number, count: number): number;
  validDomain(pointer: number, count: number): number;
};
export default runtime;
