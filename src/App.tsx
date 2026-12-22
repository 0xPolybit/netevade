import logo from "@/assets/logo.svg";

function App() {
  return (
    <main className="flex min-h-screen flex-col items-center justify-center gap-3 p-8">
      <img src={logo} alt="" className="size-14" />
      <h1 className="text-2xl font-semibold tracking-tight">NetEvade</h1>
      <p className="text-sm text-muted-foreground">Scaffold ready. See DESIGN.md and docs/.</p>
    </main>
  );
}

export default App;
