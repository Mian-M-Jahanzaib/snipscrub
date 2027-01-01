import { useEffect, useState, type ReactNode } from "react";
import { loadAbout, openPage, type About, type Page } from "./api";

interface Props {
  onError: (error: unknown) => void;
}

function useAbout() {
  const [about, setAbout] = useState<About>();
  useEffect(() => void loadAbout().then(setAbout, () => {}), []);
  return about;
}

/** Below what was found: that it may not be everything. */
export function Careful({ onError }: Props) {
  const about = useAbout();
  return (
    <p className="careful">
      SnipScrub can miss something, so have a look before you share.{" "}
      <PageLink page="mistake" onError={onError}>
        Report a mistake
      </PageLink>
      {about?.isOld && (
        <>
          {" This version is a few months old. "}
          <PageLink page="newest" onError={onError}>
            Get the newest
          </PageLink>
        </>
      )}
    </p>
  );
}

/** Which version this is, and where newer ones come from. */
export function Version({ onError }: Props) {
  const about = useAbout();
  if (!about) return null;
  return (
    <p className="careful">
      {`SnipScrub ${about.version}. `}
      {about.fromStore ? (
        "The Microsoft Store keeps it up to date. "
      ) : (
        <>
          <PageLink page="newest" onError={onError}>
            Look for a newer version
          </PageLink>
          {" or "}
        </>
      )}
      <PageLink page="mistake" onError={onError}>
        {about.fromStore ? "Report a mistake" : "report a mistake"}
      </PageLink>
    </p>
  );
}

interface PageLinkProps extends Props {
  page: Page;
  children: ReactNode;
}

function PageLink({ page, onError, children }: PageLinkProps) {
  return (
    <button
      className="link"
      title="Opens a page in your browser"
      onClick={() => openPage(page).catch(onError)}
    >
      {children}
    </button>
  );
}
