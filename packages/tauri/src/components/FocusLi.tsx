import { useEffect, useRef } from "react";

export function FocusLi({
  focused,
  children,
}: {
  focused: boolean;
  children: React.ReactNode;
}) {
  const ref = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (focused && ref.current) {
      ref.current.scrollIntoView({ block: "nearest" });
    }
  }, [focused]);
  // Scroll margin keeps the focus outline and shadow visible at the edges.
  return (
    <li ref={ref} className="scroll-my-3">
      {children}
    </li>
  );
}
