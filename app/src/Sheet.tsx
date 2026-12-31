import {
  Fragment,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent as KeyPress,
  type MouseEvent,
  type PointerEvent,
} from "react";
import { pixels, type Area, type Choice, type Picture } from "./api";
import { between, changed, markAt, zoomed, type Mark, type Point } from "./geometry";

interface Props {
  picture: Picture;
  choice: Choice;
  marks: Mark[];
  /** What to point out: a mark's id, or the name of all marks of a kind. */
  active: string | null;
  onActive: (id: string | null) => void;
  onFlip: (mark: Mark) => void;
  onDraw: (box: Area) => void;
  onError: (error: unknown) => void;
}

/** How far the mouse moves before it's drawing and not clicking. */
const STEADY = 4;

/** The picture as it would be copied now, with its marks to click on. */
export default function Sheet(props: Props) {
  const { picture, marks, active, onActive, onFlip, onDraw } = props;
  const canvas = usePixels(props);
  const stage = useRef<HTMLDivElement>(null);
  const sheet = useRef<HTMLDivElement>(null);
  const room = useRoom(stage);

  // In pixels of the screen for one of the picture. One to one is sharpest.
  const ratio = window.devicePixelRatio;
  const fit = Math.min((room.width * ratio) / picture.width, (room.height * ratio) / picture.height, 1);
  const [zoom, setZoom] = useState<number | null>(null);
  const scale = (zoom ?? fit) / ratio;

  const point = (event: { clientX: number; clientY: number }): Point => {
    const corner = sheet.current!.getBoundingClientRect();
    return { x: (event.clientX - corner.left) / scale, y: (event.clientY - corner.top) / scale };
  };

  // What's under the mouse stays there when it zooms.
  const held = useRef<{ point: Point; x: number; y: number }>(null);
  const zoomBy = (by: 1 | -1, event?: { clientX: number; clientY: number }) => {
    const next = zoomed(zoom, fit, by);
    if (next === zoom) return;
    const box = stage.current!.getBoundingClientRect();
    const clientX = event?.clientX ?? box.left + box.width / 2;
    const clientY = event?.clientY ?? box.top + box.height / 2;
    held.current = { point: point({ clientX, clientY }), x: clientX, y: clientY };
    setZoom(next);
  };
  useLayoutEffect(() => {
    if (!held.current) return;
    const { point, x, y } = held.current;
    held.current = null;
    const corner = sheet.current!.getBoundingClientRect();
    stage.current!.scrollLeft += corner.left + point.x * scale - x;
    stage.current!.scrollTop += corner.top + point.y * scale - y;
  }, [scale]);

  // The newest of these, without listening anew each time.
  const zoomNow = useRef(zoomBy);
  zoomNow.current = zoomBy;
  useEffect(() => {
    let turned = 0;
    const wheel = (event: WheelEvent) => {
      if (!event.ctrlKey) return;
      event.preventDefault();
      // A notch of a mouse wheel is 100, a touchpad sends many small ones.
      turned += event.deltaY;
      if (Math.abs(turned) < 50) return;
      zoomNow.current(turned < 0 ? 1 : -1, event);
      turned = 0;
    };
    const press = (event: KeyboardEvent) => {
      if (event.key === "Escape") stopDrawing();
      if (!event.ctrlKey) return;
      if (event.key === "+" || event.key === "=") zoomNow.current(1);
      if (event.key === "-") zoomNow.current(-1);
      if (event.key === "0") setZoom(null);
    };
    const { current } = stage;
    current!.addEventListener("wheel", wheel, { passive: false });
    window.addEventListener("keydown", press);
    return () => {
      current!.removeEventListener("wheel", wheel);
      window.removeEventListener("keydown", press);
    };
  }, []);

  const pressed = useRef<{ point: Point; x: number; y: number; moved: boolean }>(null);
  const [draft, setDraft] = useState<Area | null>(null);
  const stopDrawing = () => {
    pressed.current = null;
    setDraft(null);
  };
  const down = (event: PointerEvent) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    pressed.current = { point: point(event), x: event.clientX, y: event.clientY, moved: false };
  };
  const move = (event: PointerEvent) => {
    const start = pressed.current;
    if (!start) {
      onActive(markAt(marks, point(event))?.id ?? null);
      return;
    }
    start.moved ||= Math.hypot(event.clientX - start.x, event.clientY - start.y) > STEADY;
    if (start.moved) {
      setDraft(between(start.point, point(event), picture.width, picture.height));
    }
  };
  const up = (event: PointerEvent) => {
    const start = pressed.current;
    if (!start) return;
    stopDrawing();
    if (start.moved) {
      const box = between(start.point, point(event), picture.width, picture.height);
      if (box) onDraw(box);
    } else {
      const mark = markAt(marks, start.point);
      if (mark) onFlip(mark);
    }
  };
  // Drawing goes on past the edge; pointing something out doesn't.
  const leave = (event: MouseEvent) => event.buttons === 0 && onActive(null);

  const press = (event: KeyPress, mark: Mark) => {
    if (event.key !== " " && event.key !== "Enter") return;
    event.preventDefault();
    onFlip(mark);
  };

  const place = ({ x, y, width, height }: Area) => ({
    left: x * scale,
    top: y * scale,
    width: width * scale,
    height: height * scale,
  });
  const pointedOut = marks.find((mark) => mark.id === active);
  return (
    <section className="sheet">
      <div className="stage" ref={stage} data-fits={zoom === null}>
        <div
          className={pointedOut && !draft ? "table over" : "table"}
          onPointerDown={down}
          onPointerMove={move}
          onPointerUp={up}
          onPointerCancel={stopDrawing}
          onPointerLeave={leave}
        >
          <div
            className="paper"
            ref={sheet}
            style={{ width: picture.width * scale, height: picture.height * scale }}
          >
            <canvas
              ref={canvas}
              width={picture.width}
              height={picture.height}
              aria-label="The picture, as it will be copied"
            />
            {marks.map((mark) => {
              const isActive = mark.id === active || mark.name === active;
              const className = `mark${mark.hidden ? "" : " open"}${isActive ? " active" : ""}`;
              const [first, ...rest] = mark.boxes;
              return (
                <Fragment key={mark.id}>
                  {/* The mouse is the table's business, this one's for the keyboard. */}
                  <div
                    role="checkbox"
                    aria-checked={mark.hidden}
                    aria-label={mark.name}
                    tabIndex={0}
                    className={className}
                    style={place(first)}
                    onFocus={() => onActive(mark.id)}
                    onBlur={() => onActive(null)}
                    onKeyDown={(event) => press(event, mark)}
                  />
                  {rest.map((box, i) => (
                    <div key={i} className={className} style={place(box)} />
                  ))}
                </Fragment>
              );
            })}
            {draft && <div className="draft" style={place(draft)} />}
            {pointedOut && !draft && <Name mark={pointedOut} scale={scale} />}
          </div>
        </div>
      </div>
      <div className="zoom">
        <button aria-label="Zoom out" onClick={() => zoomBy(-1)}>
          −
        </button>
        <button title="Fit the window" onClick={() => setZoom(null)}>
          {Math.round((zoom ?? fit) * 100)}%
        </button>
        <button aria-label="Zoom in" onClick={() => zoomBy(1)}>
          +
        </button>
      </div>
    </section>
  );
}

/** What a mark is, above it or, at the top of the picture, below. */
function Name({ mark, scale }: { mark: Mark; scale: number }) {
  const [{ x, y, height }] = mark.boxes;
  const above = y * scale > 30;
  return (
    <span
      className={above ? "name above" : "name"}
      style={{ left: x * scale, top: (above ? y : y + height) * scale }}
    >
      {mark.name}
    </span>
  );
}

/** A canvas that shows the picture as it would be copied now. */
function usePixels({ picture, choice, onError }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const painted = useRef<Choice>(null);
  const latest = useRef(choice);
  const queue = useRef(Promise.resolve());
  useEffect(() => {
    const whole = { x: 0, y: 0, width: picture.width, height: picture.height };
    const areas = painted.current ? changed(painted.current, choice, picture.found) : [whole];
    painted.current = choice;
    latest.current = choice;
    if (areas.length === 0) return;
    // One after the other, each with the latest choice: the last one is right.
    queue.current = queue.current
      .then(() => pixels(picture.number, latest.current, areas))
      .then((bytes) => {
        const context = canvas.current?.getContext("2d");
        let start = 0;
        for (const { x, y, width, height } of areas) {
          const size = 4 * width * height;
          const part = new Uint8ClampedArray(bytes, start, size);
          context?.putImageData(new ImageData(part, width, height), x, y);
          start += size;
        }
      })
      .catch((error) => {
        // Nobody knows what's there now, so the next time it's all painted.
        painted.current = null;
        onError(error);
      });
  }, [picture, choice, onError]);
  return canvas;
}

/** How big an element is inside, whenever that changes. */
function useRoom(element: { current: HTMLElement | null }) {
  const [room, setRoom] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const measure = () => {
      const { clientWidth, clientHeight } = element.current!;
      const style = getComputedStyle(element.current!);
      const edge = parseFloat(style.getPropertyValue("--edge"));
      setRoom({ width: clientWidth - 2 * edge, height: clientHeight - 2 * edge });
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element.current!);
    return () => observer.disconnect();
  }, [element]);
  return room;
}
