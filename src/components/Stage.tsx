/** The picture, with a caption on top. */
import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, type ReactNode } from "react";
import { useApp } from "@/lib/app";
import type { Project } from "@/lib/bindings/Project";
import { useT } from "@/lib/i18n";
import { api, fileUrl } from "@/lib/ipc";
import { useFrame } from "@/lib/queries";
import { attach, toggle, usePlayer } from "@/lib/player";
import { UNKNOWN_COLOR } from "@/lib/project";

export function Stage({
  project,
  height,
  children,
  color = UNKNOWN_COLOR,
}: {
  project: Project;
  /** Any CSS length. The caption grows and shrinks with it. */
  height: string;
  /** The caption, or nothing. */
  children: ReactNode;
  color?: string;
}) {
  const t = useT();
  const ref = useRef<HTMLVideoElement>(null);
  const missing = useApp((s) => s.videoMissing);
  const aspect = project.video_height
    ? project.video_width / project.video_height
    : 16 / 9;
  const soundOnly = usePlayer((s) => s.soundOnly);
  const useSound = soundOnly || missing || project.video_width === 0;
  const sound = useQuery({
    queryKey: ["sound", project.id],
    queryFn: () => api.soundFile(project.id),
    enabled: useSound,
  }).data;
  const src = useSound ? sound && fileUrl(sound) : fileUrl(project.video_path);

  // The page cannot play every kind of video, but the engine can read them all.
  const second = usePlayer((s) => Math.floor(s.ms / 1000));
  const still = useFrame(
    soundOnly && !missing
      ? { ...project, captions: [], questions: [], translations: [] }
      : null,
    second * 1000,
  ).data;

  useEffect(
    () => (ref.current && src ? attach(ref.current) : undefined),
    [src],
  );

  return (
    <div
      className="bg-video relative flex w-full justify-center overflow-hidden"
      style={{ height, containerType: "size" }}
    >
      <video
        ref={ref}
        key={src}
        src={src}
        preload="auto"
        playsInline
        onClick={toggle}
        onError={() => usePlayer.setState({ soundOnly: true })}
        className={`h-full max-w-full ${useSound ? "invisible absolute" : ""}`}
      />
      {still && (
        <img src={still} alt="" className="h-full max-w-full object-contain" />
      )}
      {soundOnly && !missing && (
        <p className="bg-video/85 text-muted absolute top-2 left-4 px-2 text-sm">
          {t("noPicture")}
        </p>
      )}
      {children && (
        <div className="pointer-events-none absolute inset-x-0 bottom-6 flex justify-center px-5">
          <p
            className="m-0 text-center leading-[1.6] font-semibold text-balance"
            style={{
              color,
              fontSize: "clamp(17px, 5.9cqh, 32px)",
              // Inside the picture, except when the picture is a narrow, standing one.
              maxWidth: `max(520px, ${(95 * aspect).toFixed(1)}cqh)`,
            }}
          >
            <span className="bg-video box-decoration-clone px-3.5 py-1.5">
              {children}
            </span>
          </p>
        </div>
      )}
    </div>
  );
}
