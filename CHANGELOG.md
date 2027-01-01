## 0.4.31

- Undo after opening another project: the project that comes back brings its own file name with it. Before, it kept the name of the project opened last, and Save wrote it over that file. Its balance is calculated again too.
- The light or dark theme is kept for the next start, also in the browser. The desktop program also keeps the size of the interface (Ctrl and + or -) and of its window.
- Run series: a run that was removed can be brought back, and so can the runs shown before a saved series was opened; before, only Clear could be taken back.
- Phases: the standard deviation entered for a phase of one analysis stays when the phase means are built again; it was lost.
- Phases: a mean that was given a name of its own (Melt for Silicate glass/melt) keeps the name, the choice of the melt and its other settings when the phase means are built again; it came back under the old name without them.
- Analyses: the chart has an axis for total iron (FeOT). "Show on the Analyses chart" for iron showed MgO when the table calls its iron FeOT or Fe2O3.
- A table (CSV, Excel) dropped on the icon of the program, or named after `modalyx` on the command line, opens in the window. It was ignored without a word.
- Run series: leucite, melilite, corundum, titanite, cordierite, epidote and dolomite are abbreviated on the P-T diagram as the other minerals are.
- Mass balance: a pinned baseline is dropped when another project is opened; it compared two different charges.
- Charge: loaded masses and their weighing error show six decimals, for charges of a few milligrams written in grams.
- Excel workbook: a phase mean of several thousand analyses no longer stops the export (the list of names is cut at what one cell holds), and samples called 1.10 or 12e3 keep their names.
- Standards: the drift from the first to the last analysis is right when the hours are written without a leading zero (9:05 came after 10:30).
- Import: a folder that links back to a folder above it no longer keeps the import running, and JEOL pictures ending in .jpeg are found.
- Check for updates: after a failed download, pressing it again offers the download again. Installers of earlier updates are deleted from the temporary folder.
- Images: the points of a table with dates such as 05/01/2026, 5-Jan-26 or 1/5/2026 2:30 PM, or with date cells of Excel, are shown on the pictures of their session. Such dates were not understood, and the points were taken for those of another mount and left out.
- Tables: stage positions under X (mm), X (µm), Stage X or X-Pos are read, also without a Z column, so the points appear on the pictures; only columns named X, Y and Z were taken, and all three were needed.
- Tables: an oxide that stands in two columns (measured and normalised to 100) is counted once, from the first column; the two were added together.
- Tables: more headings are understood: SiO₂ with lowered figures, wt% SiO2, SiO2 (mass %), SiO2 %, TFeO, ΣFeO and Total Fe as FeO, Point ID, Pt., Mineral name, Oxide total and others.
- Tables laid out as in papers: a sample name in merged cells counts for the rows below it, the name of a phase in a line over its block goes into the comments, names one row above the oxides are read, and footnote marks (SiO2a, 40.12*) do not matter.
- Tables: a row of standard deviations without a name, of the number of analyses (n) or of detection limits is no longer taken for an analysis.
- Tables: a point with a name (12-3) and a phase beside it keeps both; the name was dropped.
- Command line: modalyx-cli import reads a table (CSV, Excel) as well as a session folder.
- Images: Ctrl and scroll (two fingers on a touch screen) zooms the picture at the pointer.
- Phase suggestions: "spinel" or "Cr-spinel" in a comment names the spinel the chemistry shows (chromite, Mg-Al spinel, magnetite); it was always read as Mg-Al spinel. More mineral names are understood in comments, among them nepheline, muscovite, titanite and cordierite.
- Analyses: the link "use" stays in view beside a long suggestion such as Chromite/Cr-spinel: magnesiochromite; it was cut off with the name.
- Run series: before the window closes, a question protects runs that were added from the open project and are in no file.
- Command line: two files where one is expected are an error that names the usual cause, a path with a space and no quotes; before, the second was ignored. Output cut short by another program (| head) no longer ends in an error.

## 0.4.30

- Monte Carlo: a note names every phase with fewer than five analyses. Resampling so few gives intervals that are too narrow (with two analyses, a 95 % interval holds the true mean only about half the time); the numbers themselves are unchanged. The manual has the table.
- Run series: kPa, Pa and mbar, "1e-4 GPa", "1 250 °C" and "2 h 30 min" are read. A pressure written as 10^-4 is left out of the chart; before, it was plotted as 10 GPa.
- Report (CSV and Excel): the standard deviations of the phases are listed, so that a Monte Carlo result can be calculated again from the report; single-analysis draws are named as such; a single charge no longer says that its loads were solved from the chemistry.
- Mass balance: no CIPW norm full of NaN for a melt without a composition.
- Charts: the numbers of the x axis stay when a chart is narrow, as the scatter of the Monte Carlo draws is; they could all be missing. In a narrow window the two Monte Carlo charts stand one below the other; the right one was cut off.
- Import: two analyses with the same sample, point number and total are both kept when their oxides differ; one was skipped as already present, for example where the point numbers start again for each mineral.
- Import: a row whose comment is "std" (a standard) is kept; it was taken for a standard deviation. "Average (n = 5)" and "Std. dev." rows are left out; they came in as analyses.
- Import: point names such as ol-3a are kept as the comment, a Phase and a Comment column are joined, and the columns Analysis, Mineral, Run, Sample no., Notes and Sum are recognised.
- JEOL sessions: a cell without a number in wt.qnt is reported like one in a table; it could make a project that did not open again. Such projects open now. A line missing in one of the files no longer drops the points after it.
- Phase suggestions: the comments sp and cal no longer name a point spinel or calcite; they also stand for spot and calibration, and the chemistry finds both minerals.
- Analyses: sorting by spot puts R2 before R10; the saved chart data is valid CSV whatever the names hold.
- Images: a picture larger than the graphics card takes, such as a stitched mosaic, is shown reduced; it ended the program. Fit shows the whole of a photo of 5120 pixels and more: the zoom now goes down to 0.02.
- Images: a distance measured on a picture whose width is not typed in says "no scale" and not 0.0 µm.
- Import: an analysis with an unreadable cell is replaced only by a better reading of the same analysis, no longer by another mineral with the same point number.
- Import: a sum of cations beside the oxide total is not taken for the total, and a Sample column counts before Run, Experiment or Name.
- Import: files in the older Windows encoding keep their dashes and quotes (a dash is an oxide not detected), in tables and in JEOL sessions.
- Run series and modalyx-cli run: older projects get the same repairs as when opened in the window.
- Copy table as LaTeX: a phase name with {, }, $ or \ no longer breaks the table.
- Analyses: two analyses with the same sample and point number get names of their own, R10/1 and R10/1 (2). Before, removing one from an image or listing the analyses of a mean took both.
- Images: a distance measured on a picture shown reduced stays in place on another computer and in the annotated picture.
- Phases: the TAS diagram shows no starting bulk when the loads are solved from the chemistry; it stood at the masses left on the form.
- Check the columns before import: Enter imports and Esc cancels.
- Opening another project no longer keeps the image and the analysis selected in the last one, and a file that cannot be read when picked is named; nothing happened before.
- Methods paragraph: the Selected_norm fit is described as brought to 100 % of its oxides.

## 0.4.29

- Open table: an Excel workbook with a stray cell in the far corner of a sheet ended the program (it asked for hundreds of gigabytes of memory). Sheets are now read cell by cell.
- Open table: a table with the oxides down the first column and an analysis in each further column, as papers print them, is turned round and read. Names in capitals (SIO2(WT%)) and more spellings of total iron (FeO tot, Fe2O3 total) are known; where a database gives total iron beside FeO and Fe2O3, it counts once. "40.12 ± 0.05" and "40.12(5)" are read as 40.12, and columns headed SD or 1σ are no analyses. Unicode Text files of Excel (UTF-16) and files with old Western encoding are read.
- Unsaved work comes back after a crash or a power cut: the desktop program keeps a copy while a project has unsaved changes and opens it at the next start, as the web version already did.
- Saving: a file that cannot be written (open in Excel, a full disk, no permission) is told in a dialog; before, exports failed without a word. A file is replaced only when the new one is complete. The status line gives the full path of every saved file.
- A double-click on a damaged project file says why it does not open; before, an empty window came up.
- Images: quick again when hundreds of points share one picture (slow since 0.4.27); a wrapping toolbar keeps the word "tool" with its buttons, and the two Save buttons together.
- Command line: modalyx-cli import quotes sample names that hold a comma.
- Paste a composition: database names (SIO2(WT%)) are known and total iron beside FeO and Fe2O3 counts once. A line that names no oxide (LOI, Sum) is refused or passed over; before, its number went into Other without a word.
- Analyses: cells copied from a spreadsheet are pasted as a table with Ctrl+V, without a file in between.
- On a phone, the Run card of the Charge page fits the screen.
- Many phases: the text and diagrams of the Phases page keep to the screen beside a table that runs past it, and up to eleven phases have a colour of their own.
- Mass balance: the residual chart labels its axis also when every residual is below 1 wt.%.
- Run series: the names of many runs no longer lie over each other; the P-T diagram, also when saved, then shows the runs' names, and pointing at a marker gives its phases.
- Excel workbook: no empty Final sheet while there are no phase means.
- Mass balance: an apparent gain of iron is called one, with the note on the sum of yields that goes with it, and the four tiles keep one height when the fit needs a check.
- Analyses: the axes of the chart give their unit (wt.%), as in the saved figure.
- Colours: links, the numbers of the result tiles and the phase colours have the contrast that WCAG 2.1 asks for, in both themes; several were too pale.
- Keyboard: the ring around the focused button or box is easy to see, and the list of shortcuts names Ctrl and +, - or 0 for a larger or smaller interface.
- Monte Carlo and layered charges: much faster with many phases (12 phases: 0.4 s instead of 8 s; 15 phases: under a second instead of a minute and a half, during which the window did not answer). The results are the same.
- Run series: a pressure or duration with an uncertainty or a range before its unit ("15 ± 0.5 kbar", "15-20 kbar") is converted; before, it was plotted, and written for Thermobar, as 15 GPa. atm, weeks, decimal commas ("1,5 GPa") and "1,250 °C" are read. Sort by run name puts R2 before R10.
- Mass balance: two phases with the same name make the Fit tile say Check: tables, charts and the run series find a phase by its name and showed the numbers of the first for both.
- Excel workbook: a sample or run called 0045 or 5E3 stays a name; before, it became the number 45 or 5000.
- Open table: a date and a time in two columns are both kept. Standards whose dates are written day first are compared in the order of the table.
- Save manual as PDF: when the download fails, a file of that name is left alone; before, it was deleted.
- Command line: options may stand before the file, and an unknown one is told.
- Sidebar: in a small window its rows move closer together, so that every action stays in sight.

## 0.4.28

- On macOS, and in a browser there, the hints name the Command key (Cmd+S) instead of Ctrl.

## 0.4.27

- Look: on Windows the interface uses the system font, Segoe UI with Semibold headings, drawn for screens; elsewhere, and in charts and exported figures, Liberation Sans stays. An "add a picture" link on the Images toolbar.
- Small things: the image zoom shows two decimals; the Analyses page of a project that already has phases says that analyses are needed only to build means, with a link to Phases; example entries in the empty capsule, liner, contact and domain boxes.
- Sidebar: the whole sidebar fits a 768-pixel-high screen again; before, Light theme and Check for updates lay below the bottom edge. The four lowest actions sit two to a row: Demo session and Example, Light theme and Updates (Website in the browser).
- Mass balance: Calculate and Calculate with Monte Carlo are greyed out until a phase is in the balance; the card below them says how to get one.
- Phases: the means of the analyses always show four decimals, so a column reads evenly; typed values stay as typed. The TAS diagram is drawn without grid lines, which were brighter than the field boundaries, as in the saved figure; the olivine, orthopyroxene and clinopyroxene equilibrium charts of the Mass balance page have the light grid of the other charts.
- Mass balance and Run series: the four result tiles have one height; the caption of the residual chart names the bars by the colour they have (purple); the Status column of the run series says Solved, as the Mass balance page does.
- Images: a picture from another instrument (PNG, TIFF, JPEG, BMP), or one without its JEOL text file, is placed by hand. Open it with Open table, with Add a picture on the Images page, or drop it on the window, then type the stage position of its centre and the width of its field; the analyses are placed from their stage X and Y. Before, such pictures were refused.
- Charts: no grid line is darker than the others (every tenth was, such as 50 or 20.0), and all are lighter than the data, in both themes. The chart of the analyses, the P-T diagram and the stacked modes label round steps of 1, 2 or 5.
- Analyses: the whole Phase column shows in a 1280-pixel window; the Total rule column says "no phase yet" and "no total rule", short enough to be read in full.
- Mass balance: the CIPW table has its units (wt.%, An in mol%) and right-aligned numbers; Measured FeOT in the restoration table says why it can differ from the mean on the Phases page.
- Images: Save annotated SVG and Save annotated PNG replace a label with two small buttons.
- Browser version: work brought back after a reload opens with its balance calculated, like a saved project.
- Dialogs have the margins of the cards, and text set in Segoe UI sits in the middle of its button.
- Manual and website: all pictures retaken in the desktop program.
- A phase has the same colour in the mode bars, the stacked modes of the run series, the analyses chart and the images: melt turquoise, olivine green, clinopyroxene blue. In the dark theme two phases could get the same orange; the colours are now all different.
- Images: circles and point numbers have a dark edge, so they stay readable on bright grains, and the numbers stand clear of each other, as in the saved picture.
- Classification diagrams: field lines stop behind the names of the plotted points.
- Phases: the Mineral row gives the species only; its end-members are in the Formula row and in the hover text.
- Images: on a touch screen, a tap on a point selects it.

## 0.4.26

- Open table: element wt.% columns (Si wt%, Si(Mass%) ...) are converted to oxides, all Fe as FeO, when the table has no oxide columns; the factor of each column is shown before the import. Bare element symbols are still not read, since they may hold atom % or cations.
- Mass balance: with load fractions solved from the chemistry, the weighting check solves them again with its scales, so that their share of the change is in the note.
- Run series: the labels of the P-T diagram sit above their markers, clear of the grid line of a round pressure.

## 0.4.25

- Fit RMSE: oxides that are zero in the starting material and in every phase are no longer counted, since they fit exactly whatever the proportions and only made the RMSE smaller. RMSE values are therefore somewhat higher than before (for example 0.235 instead of 0.200 wt.% with 8 of 11 oxides carrying information); the proportions and the Fe deficit do not change. The number of oxides beside the RMSE counts the same oxides.
- Mass balance: the fit that feeds the headline is repeated with every oxide weighted by 1 % of its loaded amount; when a phase changes by more than 5 wt.%, a note under the comparison table gives both values.
- Manual and tests: the nine runs of the MassBalanceCal tutorial are recalculated; the proportions agree within 0.004 with the same phases and within 0.015 when iron is left out for the Fe deficit.

## 0.4.24

- Number boxes: Tab selects the old value, so a column can be typed without the mouse; before, the new digits were added to the old ones. A decimal comma is read as a point. On a phone a swipe that starts on a number box scrolls the page and leaves the number alone.
- Mass balance: the Fit tile says Check, with the reason, when the phases do not add up to the starting material, instead of Solved. Results older than the inputs are marked and cannot be saved or copied until they are calculated again.
- Undo goes back one whole step at a time; before, it could stop at a half-typed number or stay at the same state. In the browser, work brought back with Undo is also there after a reload.
- A phase total that no real analysis has (a mistyped oxide) is drawn in amber on Phases and makes the Fit tile say Check.
- Run series: cleared runs can be brought back, and a run whose fit needs a look says Check, with the reason.
- Monte Carlo: typed phases take standard deviations (Phases page), also pasted as a third column. The interval says what was varied: the phases, the charge or both. The entered uncertainties of the charge are in the report and the workbook.
- Phases: a value typed over a mean is marked as edited by hand, has no standard deviation and stays fixed in Monte Carlo; before, the draws ignored the typed value and the interval could miss the result.
- Open table: semicolon-separated files, decimal commas and quoted cells are read; Total and DataSet/Point are read beside (Mass%) headers; stage positions in micrometres are converted to mm.
- New project starts the next charge with no file name, so that Save no longer writes over the run before. Files are named after the Run ID. A saved project opens with its balance calculated.
- Analyses: the operator's comment stands beside the spot, a note typed in the selection bar is stored as it is typed, and phases with too few analyses for an outlier check are named.
- Charge: a warning when the layer masses are still 1.00.
- Corrected: the text beside the Rhodes diagram said that iron loss from the melt puts points above the curves; it puts them below. The calculation did not change.
- Copy methods paragraph: gives the 95 % interval of the Fe deficit, what varied in Monte Carlo and how many analyses were excluded.
- Phone: the Analyses and Methods pages scroll, the table of analyses also sideways under a finger, the menu closes after a project or the demo is loaded, and row names stay in view when a table is moved sideways.
- Phone: a swipe that starts on a chart or a wide table scrolls the page; before, it did nothing or pushed the points out of the chart. Text, charts and the tools of the Images page stay inside the screen, the headings of a table stay with their columns, and a tapped analysis stays in view beside its details.
- Browser version: the first load shows how much of the program has arrived.
- The question about unsaved changes blocks the page until it is answered. In the browser, Save first goes on with what was asked for once the file is saved.
- Mass balance: a line names the means that hold analyses still to review, with a link to them; the CSV report and the workbook say the same.
- Mass balance: Go to Charge opens at the starting compositions, and the note on what is missing goes away once it is entered.
- Charge: a total far above 100 wt.% is amber, like one far below.
- Manual: four published experiments recalculated and set beside LIME, what the scales of the oxides do, and full references with DOIs. In the browser a search goes to the marked line also while the pictures are loading.
- Methods: licence and how to cite Modalyx.
- Open table: a cell with text instead of a number (n.a., #VALUE!) is named before the import and its analysis is marked to review; before, it was read as 0 without a word and lowered the phase mean.
- Mass balance: a phase without a composition is named as the reason when nothing can be calculated, and the line at the foot of the window no longer repeats the result before.
- Fit settings: the scale of an oxide cannot be 0; untick an oxide to leave it out.
- Run series: the same project is added once.
- Phases: "build again" is a button that builds the means, and it also appears when all analyses of a mean were named as another phase or as a standard.
- Browser version: an icon that does not arrive no longer shows the message that Modalyx could not be loaded.
- Plain messages for a folder without a session and for a project file that is cut off or damaged.

## 0.4.23

- Phases: the number of analyses in a mean lists exactly those analyses. Before, it searched for the name of the phase, which also brought up the other populations and rows that mention it in a comment.
- Phases: a mean says how many of its analyses are still to review, with a link to them, and when it should be built again because an analysis was included, excluded or renamed since.
- Analyses: show all, beside the filter, clears the filters.
- Images: the N and P keys go to the next and previous analysis to check.
- Images: a photo that is missing because the session folder was moved, or because the browser restored the project without it, comes back when the folder is imported again.
- In a short window the sidebar scrolls; before, the project actions were drawn over Manual and Methods.

## 0.4.22

- Images: when the other rotation setting fits the photo better, a button beside the warning switches to it, for every image of that day with the same rotation.
- Images: an analysis answers to the pointer anywhere on its circle, not only near the centre. Where circles overlap, the nearest centre counts.
- Images: the beam diameters read from the files are stated above the picture.
- Images: the photo check reads the picture again only when the image or a point has changed, not on every redraw, so large photos stay quick.
- Analyses: the column and the filter are now called Outlier / formula and Outliers and formula, after what they show. The number to review, the question before Build phase means and the stepping on the Images page also count analyses that do not fit the formula of their phase. A link beside the filter lists them.
- Phases: click the number of analyses in a mean to see them on the Analyses page.
- Browser version: a failed icon no longer stops the copy for offline use.

## 0.4.21

- Phase suggestions start from the mineral formula: the cations must fill the sites of a mineral, and anhydrous minerals are tried before hydrous ones. Tested on about 60 000 published analyses with a known phase; the scores are in the manual. The first suggestion is now right for 90 % of experimental liquids (13 % before) and 99 % of natural glasses (41 % before).
- Mineral names beside the groups: Clinopyroxene: diopside, Olivine: forsterite, Garnet: pyrope, with the end-members. Phase means are still built on the group.
- Formula check: an analysis that does not fit the formula of its phase is marked, as a possible quench crystal or beam overlap, with its cation sum beside the ideal one. The Outliers list and the N key include these analyses.
- Images: points are circles of the beam diameter, to scale, read from the session's condition files or typed in. Full line linked, dashed in the field only, dotted another day.
- Images: an overview shows only the points that no other image names. Points of other pictures no longer appear on it unasked.
- Images: the positions are checked against the photo itself (grey level against mean atomic number), with a warning when the other reading of the scan rotation fits better.
- Saved figures are drawn anew for publication: one journal column wide (90 mm), PNG at 600 dpi, colours that stay apart for colour-blind readers with a symbol for each phase, inward ticks, legend above the frame, labels clear of the data, (a) and (b) on paired charts.
- Feldspar ternary: every field name stands clear of the boundary lines; Albite and Anorthite, wider than their fields, stand beside the triangle.
- Rhodes diagram: the mean with 1 SD in both directions, and the K_D values in the legend.
- Save chart data (CSV) for every chart.
- Saved annotated image: the calibrated frame without the instrument's label bar, numbers clear of the circles, a clean scale bar, at least 300 dpi at 180 mm.
- Workbook: a first sheet Tables with the phase compositions and the mass balance ready for a manuscript; one number of decimals per column, ruled headings, print setup on every sheet.
- A Modalyx workbook opened as a table gives its analyses only. Before, the rows Mean, SD, Min and Max of its Final sheet were read as analyses too.
- CSV files with symbols such as °C open correctly in Excel.
- Phase suggestions: an analysis that totals 99 wt.% or more and fits the formula of an anhydrous mineral within 1 % is suggested as that mineral, not as amphibole or mica. A subcalcic clinopyroxene of a high-temperature run was suggested as amphibole before.
- Phase suggestions: a silica-poor melt with a low total (a carbonated or volatile-rich melt) is suggested as glass/melt; before, amphibole or a carbonate that did not fit came first.
- Phase suggestions: a phase in the name of the point set ("R12 melt", "cpx rim") decides between the phases the chemistry allows, when the comment names none. A comment with a number after the phase (ol1, cpx2) is read.
- Images: the folder names of the position file and the analysis file are matched without regard to case.
- Web version: one visit online is now enough to work offline. Before, the first visit kept no copy (the page had loaded before the offline helper took over), so going offline without a reload gave an empty page.
- Web version: the Methods page says when the browser keeps a copy for offline use.
- Run series: reverse X draws the chart and the stacked modes from high to low (melt MgO or temperature falling to the right), also in the saved figures.
- Images: with linked points only ticked, an image that names no points says that the points shown are those of its session.
- Mass balance: the save and copy buttons are set apart from the calculation buttons.
- Every page keeps its own scroll position. Before, Phases, Charge and Mass balance shared one, so a page could open part-way down.
- Website: the picture tabs show a caption for the picture chosen.

## 0.4.20

- Images: a linked point is drawn where the instrument drew its mark. The offset that the position file (_PosInfo.xml) records for each point is now applied; before, points sat a few micrometres (in one session up to 100) from their marks, often on the neighbouring grain. Against the instrument's own point screenshots of 34 point sets the median distance fell from 6 to 0.7 micrometres.
- Images: a frame saved twice (ZTR_1.tif and image003.bmp) shares its point list, so the linked points show on both pictures and no longer count as stray on the one without a position file.
- Images: a scan rotation that is recorded but was not applied by the microscope is found from the session's own files (an .ipr rotation of 0, or hand-set marks that only fit without the rotation) and set for every image of that session. The rotation switch stays as an override.
- Images: linked points only is ticked at the start. Points of other sessions and unlinked points no longer appear unasked; an image with no linked points shows the points of its own session. Remove stray points acts on the points shown.
- The workbook's image sheet gives the same positions as the viewer.
- Run series: the chart can also be drawn against the melt's MgO or the melt fraction, for Harker diagrams of the liquid line of descent.
- Phase modes, stacked: melt phases named differently in different runs (Melt, Glass, Melt) are each one band; before, a name that came back after another was counted twice and the bands passed 100 wt.%.
- Save for Thermobar: a chromite or Cr-spinel goes in the _Sp columns, as Mg-Al spinel does.
- Web version: works offline once opened and can be installed from the browser's menu; online it always uses the newest files.
- Website: the left and right arrow keys move between the picture tabs.

## 0.4.19

- Classification diagrams: the phase means and the starting bulk are named on the diagram, as in the saved figure; TAS has ticks every 2 wt.% and room for its last axis label.
- Phase modes, stacked: finer temperature, pressure and duration ticks; the axis name in its caption keeps its unit as written (°C).
- The keyboard shortcut list opens in the middle of the window.
- Save for Thermobar (CSV), on the Phases and Run series pages: melt and mineral compositions in one row per run with the column names of the Python package Thermobar (_Liq, _Ol, _Opx, _Cpx, _Plag ...), P in kbar and T in K, for thermometry and barometry.
- Run series: the melt of each run (its oxides and Mg#) can be charted against temperature, pressure or duration, to follow the liquid line of descent; it is also in the CSV table.
- Phase modes, stacked: the melt is the bottom band, hovering a band gives that phase's own mode, and a note says when two runs share the same temperature (or other value).
- Copy table and Copy summary: one button each, with the format (Markdown, LaTeX, or Excel, Word) chosen beside it and kept for every Copy button.
- Copy methods paragraph names minor oxides fitted on rows of their own and describes a layered or sandwich charge, with the fitted mass fractions when the loads were unknown.
- Saved annotated image: a long legend (many phases with colour by phase) continues on a second line instead of running off the right edge.
- Pressing I on an analysis shows its whole image, also when that image was zoomed in before.
- Run series: open, beside each run, loads that run's project in the workspace (asking first when the open one has unsaved changes).
- Run series: Save workbook (Excel) writes the table, every phase of every run with its mode and composition, and the Thermobar columns as three sheets; `modalyx-cli series ... --xlsx out.xlsx` writes the same workbook.
- Website: tabs above the main picture show the mass balance, BSE images, classification diagrams and run series pages.
- Manual and website: a picture of the classification diagrams.

## 0.4.18

- Classification diagrams: hovering a point names the analysis with its values; Save chart data writes them as CSV with the field of each point. Corner names of the ternaries are bold in saved figures.
- Pyroxene quadrilateral: a Na-rich pyroxene (Q/(Q + J) below 0.8, Morimoto 1988), such as omphacite, is reported as outside the Wo-En-Fs fields instead of being given a quadrilateral name.
- TAS: the loaded starting material is a diamond beside the melt. A composition on a field boundary or at an end-member (pure diopside, Or 100) is named instead of "outside the fields"; K-feldspar keeps its capital; corner names no longer touch the edge of saved figures.
- Mineral-melt equilibrium: orthopyroxene and clinopyroxene get the diagram olivine has (Rhodes), each with its own K_D range. Hovering a point names the analysis.
- Phase assemblages in P-T: runs at the same temperature and pressure share one marker and label instead of being drawn on top of each other; hovering a marker gives its runs and melt mode.
- Mass balance: Copy methods paragraph writes a Methods paragraph from what the project used (version and DOI, phases and analyses, fitted oxides and basis, scales, Monte Carlo, melt Fe3+/total Fe).
- Run series: Phase modes, stacked, a chart of the modes as bands adding up to 100 wt.% against temperature, pressure, duration or order, saved as SVG or PNG.
- Command line: `modalyx-cli series` prints the run series table of several projects or saved series as CSV.
- Press ? (or click "? all keys" in the status bar) for a list of every keyboard shortcut.
- Images page: with colour by phase ticked, the saved annotated image uses the phase colours and names the phases in its legend.

## 0.4.17

- Phases page: classification diagrams. TAS (Le Bas et al. 1986) for the melt, the pyroxene quadrilateral (Morimoto 1988) and the feldspar ternary (An-Ab-Or), with the analyses, the phase means and the field each mean falls in. Saved as SVG or PNG.
- Pyroxene Wo, En and Fs on the Formula line now count Mn with Fe, as Morimoto (1988) does.

## 0.4.16

- Analyses page: keys for a quick pass through the table: Up and Down move, Space includes or excludes, A takes the suggestion, N goes to the next analysis to review (unnamed, ambiguous, or an outlier without a note), I opens its image.
- Images page: colour by phase, so a point named as one phase that sits on another stands out; the marker shape still shows how the point was placed. Hovering a point now also shows its Mg number and SiO2, MgO and FeOT.
- Mass balance page: Pin as baseline. After a change and Calculate, a line gives the change in Fe deficit, sum of yields, RMSE and every mode.
- Mass balance page: a Rhodes diagram (Mg# of olivine against Mg# of the melt, with the equilibrium curves of the olivine K_D), saved as SVG or PNG.
- Run series: a P-T diagram with the phase assemblage of every run and a marker that grows with the melt fraction.
- Copy table and Copy summary also as tab-separated text, which pastes as a table into Excel and Word.
- Update check (Windows): a failed download is deleted too, and the checksum is read from any line of certutil's output, whatever the language of Windows. Web version: a program file that fails to load now shows the reload message as well.

## 0.4.15

- Update check (Windows): the downloaded installer is started only if its SHA-256 matches the one listed on the website (download/SHA256SUMS); it is downloaded into a new folder each time.
- Web version: the copy of unsaved work is written to the browser only when the project changes, not on every frame. When the program download is cut off, the page says so and offers to reload, instead of showing "Loading Modalyx..." for ever.
- modalyx-cli: a missing or unreadable file, a folder without analyses or --xlsx without a file name prints one line and exits with code 1, instead of a crash report. New --help and --version.
- A charge with more than 16 starting materials and phases together gets a message instead of stopping the program.
- Code: the command line, the web start and file reading are in their own files (cli.rs, web.rs, io.rs); clippy runs in CI.
- Website: a preview card (picture, title, description) when the link is shared.

## 0.4.14

- Web version: while a project has unsaved changes, a copy is kept in the browser, and the next visit opens it again, so a closed tab or a crashed browser loses nothing. Saving the project removes the copy.
- Web version: app/?demo=1 opens the demo session at once; the website's Try the demo buttons use it.
- Web version: a browser that cannot run Modalyx (no WebGL, for example with hardware acceleration turned off) gets a message saying so and how to fix it, instead of a blank page.
- Web version: about a third less to download at the start (6.3 to about 4.2 MB): the pictures of the manual are fetched from the website when a section shows them.
- Web version: the sidebar has a link back to the Modalyx website; on a screen narrower than 768 pixels the status line suggests turning the phone sideways or using a larger screen.
- Comparison of fits: the Status row reads "Solved" instead of "Solved; inspect fit" in each column; the text above the table already says to check the fits.
- Website: "Six steps" with Run series as the sixth, one label (Open in browser) for the browser version, the downloads in two rows of two with the command line below, SHA-256 checksums of the downloads, a BibTeX entry under Cite Modalyx, and a Copy button on each command and entry.

## 0.4.13

- Methods page rewritten: the equations of the fit, the Fe deficit, the normalised fits, Fe restoration, the K_D check and the Droop (1987) ferric iron are set as equations with sub- and superscripts, each followed by what its symbols mean, and the sources are listed one per line.
- Formulas are set as in print throughout the app: SiO2, Al2O3, H2O and CO2 with subscripts, FeOT with a superscript T, Fe2+ and Fe3+ as ions, and K_D with a subscript D, in labels, tables, hover texts, the status line, the chart axes, SVG and PNG chart exports, the LaTeX summary and the manual (in the app, on the website and in its PDF). CSV, Excel and Markdown keep plain text so they can be read by other programs.
- Check for updates, Windows: a newer version is downloaded and its installer started from inside Modalyx (Download and install), instead of sending you to the website. Modalyx then closes, asking first about unsaved changes, so the installer can replace it. On macOS and Linux the button still opens the download page.
- Status line: a long message wraps onto a second line instead of being cut off with "...", so the end of it (for example what the demo session asks you to do next) can be read.
- Calculate with Monte Carlo: the status line also gives the 95 % interval of the Fe deficit, or why the Monte Carlo did not run.
- Images page: the image line reads "µm/pixel" and "scan rotation 0°" instead of "um/pixel" and "0 deg"; the import message says "1 BSE image" instead of "1 BSE images".

## 0.4.12

- Web version: saving a file (project, report, workbook, chart, table) starts the download at once. Before, a small unstyled box asked to "click here to download your file" first.
- Phases page: with no phase yet, the page says what to do and offers Go to Analyses, instead of showing a table of row names with no columns. The Mass balance page says the same before Calculate is pressed.
- Calculate with no phase in the balance: the status line reads "Nothing to fit yet: no phase is in the balance." instead of "Dry_MB was not solved: No active phase".
- Images page, light theme: the legend of the markers is written in darker green, yellow and grey, which can be read on white.
- Monte Carlo histogram: the median is a solid line and the 2.5 % and 97.5 % limits are dashed, all in the text colour. Before, the two limits were grey and looked like grid lines.
- Three messages said "tab" for a page (Phases tab, Analyses tab); they say "page" like the rest of the program.
- Phases and Charge pages: the mouse wheel scrolls the page wherever the pointer is. Before, in a wide window it did nothing while the pointer was over the empty part to the right of the tables, and the scroll bar sat beside the tables instead of at the edge of the window. The Mass balance and Run series pages are guarded in the same way.
- Website: a robots.txt and a sitemap.xml, so search engines find the front page, the manual and the browser version.
- The installers are smaller again: the pictures of the manual are stored with fewer colours.

## 0.4.11

- Analyses page: a selected row that a filter hides leaves the selection, so Exclude, Name as... and Set note act only on rows that are shown. Before, a row clicked earlier stayed selected behind the Outliers filter.
- Monte Carlo charts: the tick labels of an axis have the same number of decimals (19.8, 20.0 instead of 19.8, 20). The vertical axis of the chart of two modes carries several labels, like its horizontal axis.
- Images page: the two save buttons are now "Save annotated image: SVG PNG", so the toolbar no longer wraps a lone button onto a row of its own.
- Run series: against "Order in the table" the chart has no vertical grid lines, since the order is not a quantity.
- Phases, Charge and Fit settings: the number boxes of a column have one width, also for values with six digits.
- Saved charts (SVG and PNG): the numbers on an axis have equal decimals, as on screen (19.8, 20.0 and not 19.8, 20).
- Run series: the chart axes carry about six labelled values, like the Monte Carlo charts. Before, a narrow range had only one or two.
- Run series: "Add the open project" confirms in the status line, with the number of the run.
- Manual: eighteen pictures retaken from this version.

## 0.4.10

- Analyses page: the selection bar has a reason / note box. Exclude writes the reason typed there into Reason / note of every selected analysis, and Set note writes it without excluding, so a decision on several outliers is recorded at once.
- Mass balance page: in a narrow window the page no longer grows wider than the window. The four result tiles share the width (four in a row, or two by two), text wraps to it, and only the wide tables (comparison of fits, oxide residuals, Fe restoration) scroll sideways. The bars of the retained modes shrink with the window.
- Mass balance page: the column of the fit to report is highlighted in the comparison table, and each result tile explains its number on hover.
- Analyses page: Enter in the reason / note box or the population box of the selection bar applies it, like the button beside it.
- Images page: the image list and the brightness and contrast row fit a narrow window.
- Analyses page: the numbered steps of the Start here box wrap in a narrow window instead of running off its edge.
- After Calculate the status bar gives the result of the reported fit (Fe deficit, sum of yields, RMSE) instead of keeping the previous message.
- Mass balance page: the Monte Carlo interval under the Fe deficit fits on one line, so the four tiles have the same height; what the interval carries is in the tile's hover text.
- Phases page: Paste a composition fills a directly entered phase from a column copied out of a spreadsheet or a paper, as on the Charge page.
- Secondary standards: Paste a reference composition fills the reference of a standard in the same way.
- Charge page: Notes is a two-line field, so a longer note is not cut off.
- The phase lists (Name as..., Phase, Type) open taller: about seventeen of the thirty choices show at once instead of nine.
- Monte Carlo charts: the axes carry more tick labels, so a narrow distribution is not left with a single number on its axis.
- Fe restoration: a closure of rounding size is written as 0 instead of 0.0e0.
- Manual page: Search the manual lists the sections that contain the words typed, with the number of lines that do, marks those lines in the text, opens the first section on Enter and scrolls to the first marked line. In a narrow window the contents become a list above the text instead of a column beside it.
- Phases page: a minor analyte that every analysis reports as zero reads "not detected" instead of 0.000 ± 0.000.
- Images page: the outlier count also says how many are still to review, the same number as on the Analyses page. In a very narrow window the two toolbars scroll sideways instead of being cut off.

## 0.4.9

- Charge page: Paste a composition fills a starting material from a column copied out of a spreadsheet (names and values, or bare values in table order, decimal comma included), instead of typing fourteen values.
- Analyses page: the outlier count shows only the included analyses still to review; after Exclude, or with a note written, it goes down.
- Fe restoration table: the melt row shows "melt" instead of a K_D of 1, and the Fe closure number says what it checks.
- Images page: after a table from another instrument, it says that the images are optional.
- Check for updates now sits at the bottom of the sidebar of the desktop application, where it is found, instead of only on the Methods page.
- The manual can be saved as a PDF (A4, Times New Roman): a button on the website's front page and manual page, and Save the manual as PDF above the contents of the Manual page in the desktop and web versions. Printing the manual page from the browser gives the same layout.
- A phase named in the comment of an analysis (ol, cpx, gl or glass, amp, and the other usual short forms, or the full name) is suggested first, with a note whether the chemistry agrees: the operator saw the texture, and chemistry alone cannot separate glass from amphibole. In the demo session the glass is now named glass, the cracked olivine olivine (left out by its total), and the mixed spot shows as an olivine outlier.
- With Monte Carlo, the 95 % interval of the Fe deficit stands under the headline number, and the page says what the interval covers (the scatter of the analyses and the entered uncertainties) and what it does not (systematic errors).
- The comparison of fits says which fit to report: the one chosen under Fit settings. The manual says how to choose it.
- The website and the README name the source of the equations: the mass-balance spreadsheet of the author's laboratory, checked by an automated test.
- A starting material that is weighed in must have a plausible composition: an empty one, or one far above 100 wt.% (a mass or a misplaced decimal point), now stops the calculation with a message naming it, instead of giving a "Solved" fit with a meaningless Fe deficit.
- When nothing can be fitted, the Mass balance page says once what is missing and opens the page to enter it, instead of five red lines; the export buttons appear only when a fit came out.
- Load synthetic example calculates straight away. The fit tile says "check the residuals below" under Solved.
- In a narrow window, such as a phone, the sidebar becomes a menu opened from a top bar, and the sidebar scrolls when the window is too short. The Mass balance buttons wrap, and the shortcut list gives way to the status message.
- The Outlier column says "MgO z +4.2", or "far high" and "far low" beyond the scale, so the score is not read as wt.%.
- Table imports accept spaced names such as "DataSet / Point" and "Sample Name" for the sample column.
- Escape closes the Unsaved changes dialog. The web version asks before the tab is closed or reloaded with unsaved changes. A picture reached twice (the demo, then its folder) is listed once.
- Website: the citation note no longer names an old version, the licence is linked, and on a phone the first button opens the browser version. The manual states the licence and how to cite Modalyx.

## 0.4.8

- The web version reads JEOL session folders with their BSE images: Import JEOL session folder asks the browser for the folder, and the files are read in the page without leaving the computer.
- Sharper text: every text size is a whole number of pixels, so letters sit on the pixel grid, most visibly in the web version on screens at 100 % scaling. Body text is 14 px and headings 24 px.
- Rounder buttons and boxes.

# Changelog

Author: Kishan Tiwari (kishantiwari@iitkgp.ac.in)

## 0.4.7

- Dialogs with a row of buttons, such as Unsaved changes, are as tall as their content again: in 0.4.6 the buttons stretched them to the height of the window.
- The pictures of the manual show the new look.
- The manual, the website and the changelog describe the look and the installers without the names of other companies.

## 0.4.6

- A new look: new colours in light and dark mode with one blue accent, the bundled Liberation Sans on every system, grouped boxes without borders, and the sidebar actions as plain blue text.
- New controls: check boxes, radio buttons, segmented controls (Dry or Wet basis in Fit settings), sliders, pop-up menus with a tick beside the chosen item, disclosure chevrons, and number boxes that look like text fields. The field with the keyboard focus gets a soft blue ring.
- Forms with right-aligned labels and colons (Run details, Monte Carlo settings, Fit settings). Dialog buttons sit at the right with the default button rightmost, and buttons that throw work away (Clear analyses, Discard changes, Clear) are red.
- Numbers in the result tables of Mass balance are right-aligned under right-aligned headings, so their decimals line up. Chart grids and tick labels are drawn in a light grey.
- The Pressure, Temperature and Duration fields on the Charge page show examples in units the Run series page reads (GPa or kbar, °C or K, h or min) while they are empty.
- The screenshots of the manual still show the look of 0.4.5.

## 0.4.5

- Build phase means stops when ticked analyses are outliers of their phase with no note, names them, and offers Show them, Build anyway or Cancel. Before, the easy path through the demo session gave wrong modes with a Solved fit.
- The buttons above the Analyses table keep their places (greyed out when they do not apply), and Clear analyses asks first, so a click can no longer land on Clear analyses after another button disappears.
- In the browser version, the Start here box speaks of tables and project files instead of JEOL folders, and links to the Quick tour of the Manual. A cancelled download no longer reports Project saved.
- The Outlier column explains its numbers, and the truth note of the demo session names the phase of each yield.
- Website: the method with its references, what has been checked, who maintains Modalyx and where to report problems; Cameca and other oxide tables are named next to JEOL.

## 0.4.4

- The manual (F1) describes the Delete key on the Images page, the remove button of a lasso selection, the Undo and Redo buttons, and that Undo brings removed points back. The note on scan rotation says when to try not applied instead of naming one group of sessions.
- The website names the current version and lists what is new in it.

## 0.4.3

- Images page: remove stray points takes the yellow and grey points you have not confirmed off the image shown, and restore removed puts them back. A single point (or a lasso selection) is removed with its button or the Delete key. The analyses stay in the project and on other images.
- Undo and Redo buttons at the foot of the sidebar, next to Ctrl+Z and Ctrl+Y.

## 0.4.2

- Points on rotated images sit where they were analysed: the scan rotation is read from the .txt sidecar, because the .ipr writes it with the opposite sign. Projects saved before take the corrected rotation when opened.
- Rotation on the Images page: as recorded, reversed or not applied, chosen for all images of the same day and rotation (some sessions record a rotation the microscope did not apply).
- Grey squares mark analyses more than 12 hours from the image instead of on another calendar date, so a run through midnight keeps its points.

## 0.4.1

- PNG figures are drawn with the bundled Liberation Sans on every system, so they are the same on Windows, macOS, Linux and in the browser.
- Modalyx builds on Linux: the window library is given its X11 and Wayland support there.
- Check for updates on the Methods page of the desktop application: asks the website for the newest version, only when pressed.
- The Windows programs and the setup program carry the logo as their file icon.
- Installers for macOS (one disk image for ARM and x86-64 processors) and Linux (.deb and .tar.gz), built on GitHub.
- The manual says where modalyx-cli is installed on each system and how to reach it from a terminal.
- A website (site/) with the manual, the web version and the installers.
- Tests run on Windows, macOS and Linux, and the web build is checked, on every push. New tests: a project of 0.3.0 gives the result of today, a session of 0.2.0 with its analyses opens and rebuilds the same result, and the full report of the demo project (Monte Carlo included) is compared with a stored copy.

## 0.4.0

- Opening a CSV or Excel table first shows which columns are read and as what, which are not read, and how iron and the total are treated. Nothing is imported until Import is pressed.
- Secondary standards: an analysis named Standard stays out of every phase mean. With a reference composition entered, the Analyses page shows the recovery and the change from the first to the last analysis; the table is copied as Markdown and written to the sheet Standards of the workbook.

## 0.3.1

- RockMin ID is cited with its paper wherever it is named: Tiwari and Ghosh (2026), SoftwareX 36, 103264.
- Minor-oxide rows vary in Monte Carlo with the uncertainty of their phase means.
- A saved run series (.modalyx-series) opens by double-click, on the Run series page.
- Tests: a project file of version 0.1.0 still opens, the console program prints its report to a pipe, and PNG export draws its text with the bundled font when the system lacks the usual sans-serif font.

## 0.3.0

### Uncertainty

- Monte Carlo can vary the starting bulk: a standard deviation for each oxide of each starting material and a weighing error of the layer masses are entered on the Charge page.
- Monte Carlo runs when only the starting composition has an uncertainty.

### Fe3+ and equilibrium checks

- The Fe restoration table shows k (total Fe) and the Fe2+-corrected K_D side by side. The melt Fe3+/total Fe of Fit settings is used for both the CIPW norm and the K_D; the equilibrium check compares the corrected value.
- Fe3+/total Fe from stoichiometry (Droop 1987) for pyroxenes, garnets and spinels, on the Formula line and the Mineral formulae sheet. Chromite and magnetite now appear on that sheet.
- Plagioclase-melt K_D(Ca-Na) is reported under the restoration table, with the guide values of Sisson and Grove (1993).
- Garnet has an equilibrium K_D(Fe-Mg) range, 0.47 +/- 0.08 (Walter 1998; Grove et al. 2013). All K_D ranges and guide values were checked against the original papers.
- Melt volatile budget for volatile-bearing charges: the volatile content the melt would hold against 100 minus its analysed total.

### Figures and tables

- Charts are saved as SVG vector drawings or 300-dpi PNG pictures, drawn from the plotted numbers. This replaces the screenshot of the window, which depended on the scroll position.
- Save annotated image on the Images page: the BSE image with points, numbers, scale bar, measured distances and a legend, as SVG or PNG.
- Copy table on the Phases page and Copy summary on the Mass balance page put manuscript tables on the clipboard as Markdown or LaTeX.
- The workbook has an Audit sheet with live Excel formulas for the calculated bulk, residuals, totals, sum of yields and Fe deficit.

### Run series

- Temperature, pressure and duration are converted to degrees C, GPa and hours (K, kbar, MPa, bar, min, s and d are understood).
- Monte Carlo error bars (68 % and 95 %) on the Fe deficit, the sum of yields and the modes.
- A series can be saved to a .modalyx-series file and opened again.

### Interface

- Dots in the sidebar mark pages that need a look: unreviewed outliers or ambiguous analyses, points outside the field of their image, a K_D outside its range or nearly dependent phase compositions.
- Previous and next outlier on the Images page step through the flagged analyses on the images they lie on.
- Up to three measured distances are kept per image, numbered, saved with the project and drawn on the annotated image.
- A click on a bar of the residual chart lists what each phase contributes to that oxide, with a link to its scatter on the Analyses page.

## 0.2.0

### Analyses

- The table has sortable columns, a fixed header, resizable columns, a text filter and a list of quick filters.
- Rows can be selected (click, Ctrl-click, Shift-click) and named, included, excluded or given a population together.
- Outlier column: analyses that stand apart from the others of their phase (modified z-score above 3.5).
- Chart: any two measured quantities against each other, coloured by phase; a click on a point selects its row.
- Open table reads Excel workbooks (.xlsx, .xlsm, .xlsb, .xls, .ods) as well as CSV, several files at once, with several blocks per sheet; rows of statistics are skipped.
- Point tables from other microprobe software (Cameca-style columns such as Point#, DataSet/Point, Sample name) are read; element, atomic and beam columns are ignored.
- Minor analytes outside the fourteen balance components (NiO, ZnO, V2O3 and others) keep their own mean, standard deviation and count per phase. In the balance they remain part of Other, unless given a row of their own.
- A minor oxide can be given its own balance row: entered for the starting materials on the Charge page, filled for the phases from the analyses, fitted or reported only, with its own scale.

### Images

- Scale bar on the image.
- Marker shapes as well as colours: circle, triangle, square.
- Brightness, contrast and automatic grey levels (display only).
- A click on a point also selects its row on the Analyses page.
- Ruler: drag to measure a distance in micrometres.
- Lasso: draw around points to select their analyses, then name, include or exclude them together.

### Mass balance

- Bar chart of the oxide residuals.
- Monte Carlo charts: histogram of the Fe deficit and a scatter of any two phase modes.
- Monte Carlo option that draws single analyses, to show the effect of phase heterogeneity.
- Equilibrium K_D column in the Fe restoration table for olivine, orthopyroxene and clinopyroxene.
- Option to recalculate whenever the inputs change.
- The K_D check is also written to the CSV report and the Fe_restore sheet.
- Save chart image (PNG) and Save chart data (CSV) under the charts.

### Run series

- New page that compares several saved projects: Fe deficit, sum of yields, RMSE, restored melt FeOT/MgO and the mode of every phase in one table, and a chart of any of these against temperature, pressure or duration.

### General

- Load demo session: a synthetic session with its image and starting composition, built into the desktop and web versions.
- Undo and redo (Ctrl+Z, Ctrl+Y).
- Shortcuts: Ctrl+S, Ctrl+Shift+S, Ctrl+O, Ctrl+Enter, Ctrl+1 to Ctrl+6, F1.
- Save writes to the project's file without asking; Save as, a list of recent files, and the file name in the title bar (Windows application).
- Tables and project files can be dropped on the page in the web version.
- Project files are saved as .modalyx; the installer makes a double-click on such a file open it. Projects saved as .json still open.
- Fixed: the sideways scroll bar of the Analyses table lay on the last row of a short table.
- A question before unsaved changes are discarded, also when a project file is dropped on the window, and an Unsaved changes mark in the status bar.
- The Windows program no longer opens a console window.
- Fixed: phase suggestions were missing after a project was opened from the command line.
- `modalyx-cli`: console front for scripts; shells wait for it and its output can be redirected or piped.
- Reports and workbooks name "Modalyx user" as author and the version that calculated them.
- The Charge page warns when the minor-oxide rows of a starting material exceed its Other.
- Manual screenshots are stored as 256-colour images (smaller program and installer).

## 0.1.0

First version: import, phase naming, image viewer, phases, charge, five mass-balance fits, Fe restoration, Monte Carlo intervals, CIPW norm, CSV and Excel export, manual.
