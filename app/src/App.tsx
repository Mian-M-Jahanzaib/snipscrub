// A placeholder: this window becomes the review window in M3.
export default function App() {
  return (
    <main>
      <h1>SnipScrub is running</h1>
      <p>
        It waits in the notification area. Checking screenshots comes next:
        this window will show what was hidden in your latest one.
      </p>
      <p className="hint">
        Closing this window keeps SnipScrub running. To stop it, choose Quit
        from the tray icon's menu.
      </p>
    </main>
  );
}
