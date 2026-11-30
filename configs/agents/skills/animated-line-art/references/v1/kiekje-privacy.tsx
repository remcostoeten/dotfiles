import { useEffect, useRef } from "react";

import { LINKS, PRIVACY } from "@/kiekje/content";
import { arm } from "@/shared/helpers/line-art";

import { Icon } from "./icons";
import { PrivacyArt } from "./privacy-art";

export function Privacy() {
  const grid = useRef<HTMLUListElement>(null);

  useEffect(() => {
    const node = grid.current;
    if (!node) return;
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (still) return;
    arm(node);
    node.dataset["live"] = "false";
    const observer = new IntersectionObserver(
      ([entry]) => {
        const seen = Boolean(entry?.isIntersecting);
        node.dataset["live"] = String(seen);
        if (seen) node.dataset["draw"] = "on";
      },
      { threshold: 0.15 },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, []);

  return (
    <section id="privacy" className="kk-section" aria-labelledby="privacy-title">
      <div className="kk-container kk-privacy">
        <header className="kk-section-head">
          <h2 id="privacy-title">Your captures stay on your machine</h2>
          <p>
            Captures go to ~/Pictures/Kiekje, recordings to ~/Videos/Kiekje, and the gallery index
            to ~/.local/share/kiekje. Nothing leaves unless you switch it on.
          </p>
          <a className="kk-link" href={LINKS.privacy}>
            Privacy details
            <Icon name="arrow" size={14} />
          </a>
        </header>
        <ul ref={grid} className="kk-facts kk-drawn">
          {PRIVACY.map((item) => (
            <li key={item.title} className="kk-fact">
              <PrivacyArt name={item.art} />
              <h3>{item.title}</h3>
              <p>{item.body}</p>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
