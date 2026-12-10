# Super Debate · Design system

Super Debate bruger Apple Human Interface Guidelines som en designreference, men er en Windows-app skrevet i Rust med `eframe` / `egui`. Derfor bruger appen Windows' almindelige vinduesramme og inputadfærd frem for at efterligne macOS' vindueschrome. Apples visuelle principper oversættes til egui-widgets, styles og layout.

## Designets tese

**Samtalen er hovedindholdet.** Kontakter, søgning og navigering er sekundære og samles i et skjulbart sidepanel. Chatten skal føles rolig, læsbar og hurtig — også når vinduet ændrer størrelse.

## Principper omsat til appen

| Valg | Sådan bruges det |
|---|---|
| Klar hierarki | Sidepanel til navigation og chatliste; hovedflade til den valgte samtale. |
| Squircles | Navigationsflader og centrale kort bruger bløde superellipse-/squircle-former i stedet for mange skarpe bokse. |
| Rolig farve | Accentfarven signalerer primære handlinger og fokus; statusfarver bruges kun til status. |
| Lyst og mørkt | To semantiske farvepaletter med samme betydning for baggrund, overflade, tekst, kant og status. Brugeren kan skifte mellem dem. |
| Adaptivt vindue | Sidepanelet kan skjules, og hovedindholdet vokser med vinduet. Minimumsvindue er 860 × 580. |
| Tastatur og pointer | Tekstfelter, knapper, Ctrl+Enter til afsendelse, hover-feedback og almindelige Windows-vindueskontroller. |
| Privatliv | 24-timers sletning er synlig i chatten og håndhæves på serveren. |

## Retningslinjer brugt

Anbefalingerne her er baseret på de følgende faktiske Apple-retningslinjer fra `apple-design`-skillen:

- **Gruppering og hierarki** — `references/hig/layout.md › Visual hierarchy`: “Group related items to clearly express related information or functions.” Derfor har navigation, chatliste og beskedflade adskilte områder.
- **Progressiv visning** — `references/hig/layout.md › Visual hierarchy`: “Use progressive disclosure to make layouts cleaner and easier to interact with.” Derfor er sidepanelet skjulbart, og indstillinger holdes på en separat side.
- **Tilpasning** — `references/hig/layout.md › Adaptability`: “Design a layout that adapts gracefully and consistently.” Derfor kan sidepanelet skjules, og vinduet kan ændres i størrelse uden at skifte funktionalitet.
- **Læsbarhed** — `references/hig/typography.md › Ensuring legibility`: “Use font sizes that most people can read easily.” Derfor bruges systemets UI-font, en tydelig størrelse-/vægt-hierarki og en minimumsstørrelse for vinduet.
- **Farvesemantik** — `references/hig/color.md › Best practices`: “Avoid using the same color to mean different things.” Accent, succes, fejl og sekundær tekst har hver deres rolle i både lyst og mørkt tema.
- **Ikke kun farve** — `references/hig/color.md › Inclusive color`: “Avoid relying solely on color to differentiate between objects.” Status vises derfor både med tekst og farve.
- **Tilgængelig betjening** — `references/hig/buttons.md › Best practices`: “Make buttons easy for people to use.” Eguis interaktionsstørrelse er sat til 44 × 44 px som et rummeligt desktop-mål; tætte teksthandlinger er placeret separat.
- **Sidepanel** — `references/hig/sidebars.md › Best practices`: “Consider letting people hide the sidebar.” Appen har en synlig skjul/vis-handling, så chatten kan få mere plads.
- **Vinduer** — `references/hig/windows.md › Best practices`: “Make sure that your windows adapt fluidly to different sizes.” Appen bruger standard vinduesdekorationer og et minimumsmål, men kan forstørres frit.
- **Desktop-kontekst** — `references/hig/designing-for-macos.md › Best practices`: Apple fremhæver resizable vinduer, menu-bar-adgang og tastaturgenveje. Vi viderefører de generelle desktopprincipper, men bruger Windows' egne vindueskontroller og genveje.

## Bevidste afvigelser

- Appen har en synlig lys/mørk-indstilling i stedet for at følge Windows' udseende automatisk. Det gør visningen forudsigelig i første version, men en fremtidig version bør også kunne følge systemindstillingen.
- `egui` leverer ikke en fuld native Windows-menulinje i denne implementering. De vigtigste handlinger er derfor i appens synlige navigation og indstillinger.
- Squircles er tegnet som en superellipse med p=4, ikke som almindelige cirkulære border-radius-hjørner.

## Audit af første version

- **Accessibility:** tekstlabels ledsager navigation; adgangskodefelter maskeres; klikmål er rummelige; status vises både med tekst og farve. Skærmlæser- og 200 %-skaleringstest kræver stadig manuel test på Windows.
- **Platform conventions:** standard Windows-vinduesramme, resize, pointer-feedback og tastaturgenvej til send. En rigtig menulinje og flere globale genveje er ikke implementeret endnu.
- **Visual design and craft:** begrænset accentpalet, semantiske farver, superellipse-navflader, systemfont og to udseender.
- **Interaction:** opdateringer bekræftes før installation; beskedsletning har bekræftelse; live-opdateringer genindlæser servertilstand.
- **Writing:** korte danske labels, konkrete fejlbeskeder og synlig forklaring af 24-timers sletning.
