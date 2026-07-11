import { useEffect, useMemo, useState } from "react";
import { InspectorPanel } from "./components/InspectorPanel";
import { loadScene } from "./services/storage";

export interface AppProps {
  projectId: string;
  initialScene?: string;
}

export function App({ projectId, initialScene }: AppProps) {
  const [scene, setScene] = useState(initialScene ?? "");
  const normalized = useMemo(() => scene.trim(), [scene]);

  useEffect(() => {
    if (!initialScene) {
      loadScene(projectId).then(setScene);
    }
  }, [initialScene, projectId]);

  return <InspectorPanel value={normalized} onChange={setScene} />;
}
