import { redirect } from "next/navigation";
import { fetchBuild } from "../../../../lib/api";
import { clampStep } from "../../../../lib/viewer";
import { Viewer } from "./Viewer";

export const metadata = {
  robots: { index: false },
};

type PageProps = {
  params: Promise<{ id: string }>;
  searchParams: Promise<{ step?: string }>;
};

export default async function BuildPage({ params, searchParams }: PageProps) {
  const { id } = await params;
  const { step: stepParam } = await searchParams;
  const kitId = Number(id);
  if (!Number.isInteger(kitId) || kitId <= 0) {
    redirect(`/kits/${id}`);
  }

  const build = await fetchBuild(kitId);
  if (build === null) {
    redirect(`/kits/${kitId}`);
  }

  const initialStep = clampStep(stepParam ?? null, build.steps.length);

  return <Viewer build={build} initialStep={initialStep} />;
}