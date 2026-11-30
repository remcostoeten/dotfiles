import { STEPS } from "@/kiekje/content";

import { useDrawn } from "./art";
import { HowArt } from "./how-art";

export function How() {
  const drawn = useDrawn<HTMLOListElement>(0.2);

  return (
    <section id="how" className="kk-section" aria-labelledby="how-title">
      <div className="kk-container">
        <header className="kk-section-head">
          <h2 id="how-title">Capture first, select second</h2>
          <p>
            Kiekje grabs every monitor the moment you press the key and keeps that frame still while
            you choose. What you select is what was on screen then, not what is there when you let
            go.
          </p>
        </header>
        <ol ref={drawn} className="kk-drawn kk-how-steps">
          {STEPS.map((step, index) => (
            <li key={step.id} className="kk-how-step">
              <div className="kk-surface kk-how-art">
                <HowArt step={step.id} delay={index * 120} />
              </div>
              <h3>{step.title}</h3>
              <p>{step.body}</p>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}
