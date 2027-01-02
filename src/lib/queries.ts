/** Things read from the engine and kept until something changes them. */
import { QueryClient, useQuery } from "@tanstack/react-query";
import { useApp } from "./app";
import type { Project } from "./bindings/Project";
import { api } from "./ipc";

export const client = new QueryClient({
  defaultOptions: {
    queries: { staleTime: Infinity, refetchOnWindowFocus: false, retry: false },
  },
});

export const useLoudness = (id: string) =>
  useQuery({ queryKey: ["loudness", id], queryFn: () => api.loudness(id) })
    .data;

/** Read again when a question is answered. */
export function useDoubtMarks(id: string, openQuestions: number) {
  return useQuery({
    queryKey: ["doubtMarks", id, openQuestions],
    queryFn: () => api.doubtMarks(id),
    enabled: openQuestions > 0,
  }).data;
}

export const useWordLists = () =>
  useQuery({ queryKey: ["wordLists"], queryFn: api.wordLists }).data ?? [];

export const refreshWordLists = () =>
  client.invalidateQueries({ queryKey: ["wordLists"] });

/** Free disk space. Read again when a pack has been added or removed. */
export function useFreeSpace() {
  const packs = useApp((s) => s.packs);
  return useQuery({
    queryKey: ["freeSpace", packs.map((p) => p.installed).join()],
    queryFn: api.freeSpace,
  }).data;
}

/** One picture as it will be in the finished video. `project` needs only the captions to show. */
export function useFrame(project: Project | null, ms: number) {
  return useQuery({
    queryKey: ["frame", project, ms],
    queryFn: async () => {
      const bytes = await api.previewFrame(project!, ms);
      return new Promise<string>((done, failed) => {
        const r = new FileReader();
        r.onload = () => done(r.result as string);
        r.onerror = failed;
        r.readAsDataURL(new Blob([bytes], { type: "image/jpeg" }));
      });
    },
    enabled: !!project,
    placeholderData: (before) => before,
    gcTime: 10_000,
  });
}
