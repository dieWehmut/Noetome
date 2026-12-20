type StepKey = "import" | "scope" | "run" | "read" | "export";

const STEPS: ReadonlyArray<[StepKey, string]> = [
  ["import", "资料"],
  ["scope", "选页"],
  ["run", "整理"],
  ["read", "阅读"],
  ["export", "导出"],
];

export default function GuideSteps({ step }: { step: StepKey }) {
  const current = STEPS.findIndex(([key]) => key === step);
  return (
    <ol className="g-steps" aria-label="整理步骤">
      {STEPS.map(([key, label], index) => (
        <li key={key} aria-current={index === current ? "step" : undefined} data-past={index < current ? "true" : undefined}>
          <span>{String(index + 1).padStart(2, "0")}</span> {label}
        </li>
      ))}
    </ol>
  );
}
