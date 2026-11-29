/** The lesson card shown above the game: what to do, why, an optional hint, and how to move on. */
import { h } from './dom';
import type { Translator } from './i18n';
import { tutorialLabels, type Step } from './tutorial';

export interface CardState {
  lessonTitle: string;
  /** Zero-based index of the current step. */
  index: number;
  total: number;
  /** `null` once the lesson is finished. */
  step: Step | null;
  /** Values for the `{placeholders}` of the lesson texts, read from the engine's rules. */
  params: Record<string, number>;
  hintOpen: boolean;
  /** Title of the lesson that follows, if any. */
  nextTitle: string | undefined;
}

export interface CardActions {
  onAck(): void;
  onToggleHint(): void;
  onLeave(): void;
  onNext(): void;
  onList(): void;
}

function button(label: string, onclick: () => void, secondary = true): HTMLButtonElement {
  return h(
    'button',
    { type: 'button', class: secondary ? 'secondary' : undefined, onclick },
    label,
  );
}

/** Builds the card's children for the current state (the caller owns the container). */
export function buildTutorialCard(
  tr: Translator,
  s: CardState,
  actions: CardActions,
): (HTMLElement | string)[] {
  const finished = s.step === null;
  const params = { ...tutorialLabels(tr), ...s.params };
  const head = h(
    'p',
    { class: 'tutorial-head' },
    h('strong', {}, tr.t('tutorial.lesson_label', { title: s.lessonTitle })),
    ' · ',
    finished
      ? tr.t('tutorial.done')
      : tr.t('tutorial.step', { current: s.index + 1, total: s.total }),
  );
  const bar = h('progress', {
    max: s.total,
    value: finished ? s.total : s.index,
    'aria-label': tr.t('tutorial.progress_label'),
  });
  if (!s.step) {
    return [
      head,
      bar,
      h(
        'div',
        { class: 'tutorial-actions' },
        s.nextTitle
          ? button(tr.t('tutorial.next_lesson', { title: s.nextTitle }), actions.onNext, false)
          : '',
        button(tr.t('tutorial.all_lessons'), actions.onList),
        button(tr.t('tutorial.skip'), actions.onLeave),
      ),
    ];
  }
  const step = s.step;
  const children: (HTMLElement | string)[] = [
    head,
    bar,
    h('p', { class: 'tutorial-text' }, tr.t(step.text, params)),
  ];
  if (step.why) {
    children.push(
      h(
        'p',
        { class: 'muted' },
        h('strong', {}, tr.t('tutorial.why_label')),
        ' ',
        tr.t(step.why, params),
      ),
    );
  }
  if (step.hint && s.hintOpen) {
    children.push(h('p', { class: 'tutorial-hint', role: 'note' }, tr.t(step.hint, params)));
  }
  const row = h('div', { class: 'tutorial-actions' });
  if (step.until.type === 'acknowledged') {
    row.append(button(tr.t('tutorial.ack'), actions.onAck, false));
  }
  if (step.hint) {
    const hint = button(
      tr.t(s.hintOpen ? 'tutorial.hint_hide' : 'tutorial.hint_show'),
      actions.onToggleHint,
    );
    hint.setAttribute('aria-expanded', String(s.hintOpen));
    row.append(hint);
  }
  row.append(button(tr.t('tutorial.skip'), actions.onLeave));
  children.push(row);
  return children;
}
