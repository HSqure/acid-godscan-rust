export interface InspectorPanelProps {
  value: string;
  onChange(value: string): void;
}

export function InspectorPanel({ value, onChange }: InspectorPanelProps) {
  return <textarea value={value} onChange={(event) => onChange(event.target.value)} />;
}
