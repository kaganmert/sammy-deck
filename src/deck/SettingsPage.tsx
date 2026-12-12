import { useEffect, useState } from "react";
import { commands } from "@/bindings";
import type { LanguageChoice } from "@/bindings";
import { words } from "@/i18n";
import { Switch } from "./Switch";

/** Settings: the language the interface is in, and launch at login. */
export function SettingsPage() {
  // Nothing until it has been asked.
  const [language, setLanguage] = useState<LanguageChoice | null>(null);
  const [launches, setLaunches] = useState<boolean | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    void commands.languageChoice().then(setLanguage);
    // The operating system keeps launch at login, and it can change there
    // while this page is open.
    function readLaunches() {
      commands.launchesAtLogin().then(setLaunches, (problem) => setProblem(String(problem)));
    }
    readLaunches();
    window.addEventListener("focus", readLaunches);
    return () => window.removeEventListener("focus", readLaunches);
  }, []);

  function chooseLanguage(choice: LanguageChoice) {
    setProblem(null);
    commands.chooseLanguage(choice).then(
      () => setLanguage(choice),
      (problem) => setProblem(`${words.notKept} ${String(problem)}`),
    );
  }

  function launchAtLogin(on: boolean) {
    setProblem(null);
    commands.launchAtLogin(on).then(setLaunches, (problem) => setProblem(String(problem)));
  }

  return (
    <article className="max-w-xl">
      <h1 className="text-[20px] leading-7 font-semibold">{words.settings}</h1>

      <div className="mt-5 flex items-center gap-3">
        <label htmlFor="language" className="flex-1">
          {words.language}
        </label>
        <select
          id="language"
          className="rounded-md bg-muted px-2 leading-6 text-foreground disabled:opacity-50"
          value={language ?? "system"}
          disabled={language === null}
          onChange={(event) => chooseLanguage(event.target.value as LanguageChoice)}
        >
          <option value="system">{words.sameAsSystem}</option>
          {/* Each in its own words, for somebody who cannot read the other. */}
          <option value="en">English</option>
          <option value="tr">Türkçe</option>
        </select>
      </div>

      <div className="mt-4 flex items-start gap-3">
        <div className="flex-1">
          <p id="launch-at-login">{words.launchAtLogin}</p>
          <p className="text-muted-foreground">{words.launchAtLoginWhy}</p>
        </div>
        <Switch
          aria-labelledby="launch-at-login"
          on={launches ?? false}
          disabled={launches === null}
          onClick={() => launchAtLogin(!launches)}
        />
      </div>

      {problem && (
        <p role="alert" className="mt-4 text-muted-foreground select-text">
          {problem}
        </p>
      )}
    </article>
  );
}
