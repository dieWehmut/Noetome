import AppIcon from "./AppIcon";
import type { GuideProgress } from "./guideProgress";

export default function GuideMeter({ progress, active }: { progress: GuideProgress; active: boolean }) {
  const { label, done, total, unit, message } = progress;
  const bad = (n: number) => !Number.isSafeInteger(n) || n < 0;
  const unknown = total === 0;
  const anomaly = bad(done) || bad(total) || (total > 0 && done > total);
  const determinate = !anomaly && total > 0;
  const indeterminate = !anomaly && unknown && active;

  return (
    <section className="g-panel" aria-label={label}>
      <div className="g-stack">
        <div className="g-between">
          <h3 className="g-row g-fill"><AppIcon name="pulse" /><span>{label}</span></h3>
          <span className="g-row"><span>{done} / {total} {unit}</span>{!anomaly && unknown ? <span className="g-tag">总数未知</span> : null}</span>
        </div>
        {anomaly ? (
          <div className="g-error g-row" role="alert"><AppIcon name="info" /><span>进度记录异常：处理数或总数不正确，请核对记录</span></div>
        ) : (determinate || indeterminate) ? (
          <progress className="g-progress" aria-label={`${label}进度`} max={determinate ? total : undefined} value={determinate ? done : undefined} />
        ) : null}
        {message ? <p className="g-muted">{message}</p> : null}
      </div>
    </section>
  );
}
