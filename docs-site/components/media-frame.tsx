'use client';
import { ImageZoom } from 'fumadocs-ui/components/image-zoom';

export interface MediaFrameProps {
  src: string;
  alt: string;
  caption?: string;
  badge?: string;
  width?: number;
  height?: number;
}

export function MediaFrame({
  src,
  alt,
  caption,
  badge,
  width,
  height,
}: MediaFrameProps) {
  return (
    <figure className="my-6 overflow-hidden rounded-xl border border-fd-border bg-fd-card shadow-sm">
      <div className="relative bg-fd-muted/30">
        {badge ? (
          <span className="pointer-events-none absolute right-3 top-3 z-10 rounded-full border border-white/15 bg-black/70 px-2.5 py-0.5 text-[11px] font-semibold tracking-wide text-white backdrop-blur-sm">
            {badge}
          </span>
        ) : null}
        <ImageZoom
          src={src}
          alt={alt}
          width={width ?? 1280}
          height={height ?? 800}
          className="m-0 block h-auto w-full object-contain"
        />
      </div>
      {caption ? (
        <figcaption className="border-t border-fd-border bg-fd-card px-4 py-2.5 text-center text-xs text-fd-muted-foreground">
          {caption}
        </figcaption>
      ) : null}
    </figure>
  );
}
