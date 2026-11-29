import { t } from "../i18n/uk";

type Props = { title: string; soonTitle: string; soonText: string; stage: number };

// Сторінка-заглушка для розділів, які зʼявляться в наступних етапах.
export function Placeholder({ title, soonTitle, soonText, stage }: Props) {
  return (
    <>
      <div className="head">
        <h1>{title}</h1>
      </div>
      <section className="soon">
        <span className="stage">{t.stage(stage)}</span>
        <b>{soonTitle}</b>
        <span>{soonText}</span>
      </section>
    </>
  );
}
