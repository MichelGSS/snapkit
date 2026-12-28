'use client';

import { useState } from 'react';

interface ShowcaseItem {
  id: string;
  label: string;
  badge?: string;
  src: string;
  alt: string;
  caption: string;
}

export function LandingShowcase({ items }: { items: ShowcaseItem[] }) {
  const [activeId, setActiveId] = useState(items[0]?.id ?? 'editor');
  const active = items.find((item) => item.id === activeId) ?? items[0];

  if (!active) return null;

  return (
    <div className="mx-auto mt-10 w-full max-w-5xl">
      <div className="mb-4 flex flex-wrap items-center justify-center gap-2">
        {items.map((item) => {
          const isSelected = item.id === active.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => setActiveId(item.id)}
              className={`inline-flex items-center gap-2 rounded-full border px-4 py-1.5 text-sm font-medium transition ${
                isSelected
                  ? 'border-fd-primary bg-fd-primary text-fd-primary-foreground shadow-sm'
                  : 'border-fd-border bg-fd-card text-fd-muted-foreground hover:border-fd-primary/40 hover:text-fd-foreground'
              }`}
            >
              <span>{item.label}</span>
              {item.badge ? (
                <span
                  className={`rounded-full px-1.5 py-0.5 text-[10px] font-semibold uppercase ${
                    isSelected
                      ? 'bg-white/20 text-white'
                      : 'bg-fd-muted text-fd-muted-foreground'
                  }`}
                >
                  {item.badge}
                </span>
              ) : null}
            </button>
          );
        })}
      </div>

      <div className="overflow-hidden rounded-2xl border border-fd-border bg-fd-card shadow-xl">
        <div className="relative bg-fd-muted/30">
          {active.badge ? (
            <span className="pointer-events-none absolute right-4 top-4 z-10 rounded-full border border-white/15 bg-black/70 px-2.5 py-0.5 text-xs font-semibold text-white backdrop-blur-sm">
              {active.badge}
            </span>
          ) : null}
          <img
            src={active.src}
            alt={active.alt}
            className="block h-auto w-full object-contain"
          />
        </div>
        <div className="border-t border-fd-border bg-fd-card px-5 py-3 text-center text-xs text-fd-muted-foreground">
          {active.caption}
        </div>
      </div>
    </div>
  );
}
