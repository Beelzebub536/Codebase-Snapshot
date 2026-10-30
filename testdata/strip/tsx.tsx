// Line comment
/* Block comment */
export function App() {
  const label = "// not a comment";
  return (
    <div>
      {/* JSX comment */}
      <span>{label}</span>
    </div>
  );
}
