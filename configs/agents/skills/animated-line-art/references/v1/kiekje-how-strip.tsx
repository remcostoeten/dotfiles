import { STEPS } from "@/kiekje/content";

import { useDrawn } from "./art";
import { HowArt } from "./how-art";

export function How() {
  const drawn = useDrawn<HTMLDivElement>(0.2, 6, 900);

  return (
    <section id="how" className="kk-section" aria-labelledby="how-title">
      <div className="kk-container">
        <header className="kk-section-head">
          <p className="kk-index">01 / how it works</p>
          <h2 id="how-title">Capture first, select second</h2>
          <p>
            Kiekje grabs every monitor the moment you press the key and keeps that frame still while
            you choose. What you select is what was on screen then, not what is there when you let
            go.
          </p>
        </header>
        <div ref={drawn} className="kk-drawn kk-how">
          <div className="kk-surface kk-stage kk-how-stage">
            <HowArt />
          </div>
          <ol className="kk-how-steps">
            {STEPS.map((step, index) => (
              <li key={step.id} className="kk-how-step">
                <span className="kk-how-index">
                  {String(index + 1).padStart(2, "0")}
                  <i className="kk-how-bar" aria-hidden="true" />
                </span>
                <h3>{step.title}</h3>
                <p>{step.body}</p>
              </li>
            ))}
          </ol>
        </div>
      </div>
    </section>
  );
}
