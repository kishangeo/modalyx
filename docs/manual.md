# Modalyx user manual

Author: Kishan Tiwari (kishantiwari@iitkgp.ac.in)

Modalyx turns electron microprobe (EPMA) spot analyses of an experimental charge into phase compositions, phase proportions and a signed estimate of how much iron the charge lost or gained. This manual follows the order of the sidebar: Analyses, Images, Phases, Charge, Mass balance, and then Run series, which compares several saved projects. The same text is available inside the application under Manual, where the box Search the manual above the contents lists the sections that contain the words typed, with the number of lines that do; those lines are marked in the text, Enter opens the section with the most such lines, and a section opened from a search scrolls to its first marked line.

All screenshots use the synthetic demo session in the examples folder of the repository. No laboratory data are shown.

## 1. What Modalyx does

Modalyx answers three questions about a run product.

- What is each phase made of? Spot analyses are named, checked and averaged into one composition per phase.
- How much of each phase is there? A least-squares mass balance finds the phase yields that reproduce the starting composition.
- Did the charge lose iron? Iron is left out of the fit, so the difference between the iron that was loaded and the iron found in the phases is an independent result: the apparent Fe deficit.

It also restores the lost iron to the phases under a stated model, propagates the scatter of the analyses through the balance with a Monte Carlo calculation, and calculates the CIPW norm of the melt.

The application handles a single starting material, two layers (A | B) and sandwich charges (A | B | A and A | B | C), with or without water and carbon dioxide.

Modalyx is free software under the MIT License (the LICENSE file of the repository, github.com/kishangeo/modalyx). To cite it, use the DOI of the version you used, given on the website and in the README; the concept DOI 10.5281/zenodo.24786204 always points to the newest version. When the phase suggestions are used, also cite Tiwari and Ghosh (2026), SoftwareX 36, 103264.

> Modalyx suggests and calculates; it does not decide. Phase names, the analyses that enter a mean and the fit that is reported remain your choices, and every choice is saved with the project.

## 2. Installing and starting

### Windows installer

Run the Windows installer (modalyx-setup.exe from the website, modalyx_0.4.31_x64-setup.exe on GitHub) and follow the steps. The installer is not signed, so Windows SmartScreen shows a warning the first time: choose More info, then Run anyway. Modalyx then appears in the Start menu, and a double-click on a project file (.modalyx) opens it in Modalyx.

### macOS

Open modalyx-macos.dmg and drag Modalyx to Applications. It runs on macOS 11 or later, on ARM and x86-64 processors. The application is not signed with a developer certificate, so macOS refuses the first start: open System Settings, Privacy & Security, and choose Open Anyway next to the message about Modalyx. On macOS 14 and earlier, a right-click on Modalyx and Open does the same. Project files are opened from inside Modalyx or dropped on its window.

### Linux

On Debian and Ubuntu, install the package with sudo apt install ./modalyx-linux.deb; Modalyx then appears in the applications menu. On other distributions, unpack modalyx-linux.tar.gz and start modalyx; keep modalyx-cli beside it. If the window does not open there, install the libraries libxkbcommon and libxkbcommon-x11 with the package manager of the system. Both need a 64-bit Intel or AMD system at least as new as Ubuntu 22.04.

The macOS and Linux versions are built and tested automatically with every release, but they have had less use than the Windows version. Please report anything that does not work.

### Without installing

modalyx.exe is a single file. Copy it anywhere and double-click it. A session folder or a project file dropped on the exe opens directly.

### Web version

The web version runs entirely in the browser; nothing is uploaded. It opens tables (CSV and Excel) and project files, also when they are dropped on the page, reads JEOL session folders with their BSE images through Import JEOL session folder (the browser asks to confirm the folder; the files are read in the page, not sent anywhere), does the full calculation, and loads the built-in demo session with its image. A session folder cannot be dropped on the page: use the button. The pictures of a folder stay in the page until it is closed, so a saved project shows them again only after the folder is imported once more. The screenshots in this manual were taken in the Windows application; in the web version the sidebar shows one Save project button where the Windows application has Save, Save as and Open recent.

While a project has unsaved changes, the web version keeps a copy of it in the browser (local storage, on your computer), and the next visit in the same browser opens it again; saving the project, or returning it to its saved state, removes the copy. A very large project (more than about 5 MB) is not kept. The address app/?demo=1 opens the demo session straight away; the website's Try the demo button uses it. The sidebar's Modalyx website leads back to the downloads and the manual. Once the web version has been opened, it also works without a network connection, in the same browser: it keeps a copy of its files, and while online it always uses the server's, so a new version is never hidden behind the copy. Browsers that support it (Chrome, Edge) offer to install it from their menu (Install Modalyx, or Add to home screen on a phone); it then opens in a window of its own. If the browser cannot run the program (it needs WebGL, which a browser with hardware acceleration turned off may lack), the page says so instead of staying blank. One visit online is enough, and the Methods page says when the copy is ready.

### Building from source

Install Rust, then run cargo build --release in the repository. The program is written to target/release/modalyx.exe. The README lists the commands for the web build and the installer.

## 3. The window at a glance

![The window on first start](img/01-start.png)

The window has three parts.

- The sidebar on the left lists the five steps of the workflow in order, followed by Run series (section 13). The number on the right of a step is a count: analyses included out of analyses imported, images found, phases defined, and the Fe deficit once a balance has been calculated (or recalculate, when the inputs have changed since).
- The page in the middle belongs to the selected step. Its title and a one-line description are at the top. The blue button on a page is the usual next action.
- The status bar at the bottom reports what the last action did, for example how many analyses were imported, or the Fe deficit, sum of yields and RMSE after Calculate. On its right it lists the main keyboard shortcuts, and it shows Unsaved changes whenever the project differs from the file last saved or opened.

A small dot on the number of a step means that something on that page needs a look. Hover over the step to read why.

| Dot on | Colour | Meaning |
|---|---|---|
| Analyses | amber | Included analyses flagged as outliers that have no note yet, or analyses that could be mineral or glass and are not named. |
| Images | red | Points that a position file names for an image but that fall outside its calibrated field. |
| Mass balance | amber | The inputs changed since the last calculation, the fit should be checked (the Fit tile says why), or the Fe-Mg K_D of a mineral lies outside its equilibrium range. |
| Mass balance | red | The phase compositions are nearly linearly dependent (Gram determinant below 0.0001), so their modes trade off. |

The dot on Analyses goes away when each flagged analysis is either excluded or given a note in Reason / note. A note stays when you tick the analysis again, and still counts as reviewed; the status bar says so, and clearing the note brings the analysis back for review.

Below the steps, Manual opens this text (Save the manual as PDF, above its contents, gives the same text with its pictures as an A4 PDF) and Methods lists the equations and sources. At the bottom of the sidebar are the project buttons.

| Button | What it does |
|---|---|
| New project | Starts the next charge with everything empty and no file name. Keep one project per charge, and compare the saved projects under Run series. |
| Open project | Opens a project file saved earlier (.modalyx, or .json from earlier versions) and calculates its balance. Monte Carlo runs when you press its button. |
| Save | Saves everything: analyses, phase names, image verdicts, phases, charge, settings. The first time it asks for a file name and offers the Run ID of the Charge page; after that it writes to the same file without asking. |
| Save as | Saves under a new name and continues in that file. |
| Open recent | Lists the last project files you opened or saved. |
| Demo session | Loads a synthetic microprobe session that is built into the program: 25 analyses, one BSE image and the starting composition. Use it to try every step (section 4). |
| Example | Loads a two-phase case with a known answer, calculates it and opens the Mass balance page. |
| Light theme / Dark theme | Switches the colours. The choice is kept for the next start; the desktop application also keeps the size of the interface and of its window. |
| Updates | Desktop application only; in the browser this button is Website. Checks for updates: asks the website for the newest version number and shows the answer on the Methods page. When a newer version exists, Windows offers Download and install: the installer is downloaded, checked against the SHA-256 the website lists (a download that does not match is not started), and started from inside Modalyx, which then closes (asking first about unsaved changes) so that the installer can replace it. On macOS and Linux a link opens the download page. Nothing is sent, and nothing is asked unless the button is pressed. |

You can also drop a session folder, a project file, a saved run series or a table (CSV or Excel) onto the window.

Once the project has a file, the title bar of the window shows its name, with an asterisk while there are unsaved changes. In the web version one Save project button takes the place of Save and Save as, and the browser downloads the file.

### Keyboard shortcuts

| Keys | Action |
|---|---|
| Ctrl+S | Save the project to its file. |
| Ctrl+Shift+S | Save as: choose a new file name. |
| Ctrl+O | Open a project. |
| Ctrl+V | On the Analyses page, when no box is being typed in: paste a table copied from a spreadsheet (section 5). |
| Ctrl and +, - or 0 | Desktop application: the whole interface larger, smaller or at its usual size. |
| Ctrl+Z | Undo the last change to the project. |
| Ctrl+Y or Ctrl+Shift+Z | Redo. |
| Delete | On the Images page: remove the selected point, or every point of a lasso selection, from the image shown. |
| Up, Down, Space, A, N, I | On the Analyses page, when no box is being typed in: move through the rows, include or exclude, take the suggestion, go to the next analysis to review, open its image (section 5). |
| N, P | On the Images page, when no box is being typed in: the next or previous analysis to check (section 6). |
| Ctrl+Enter | Calculate and open the Mass balance page. |
| Ctrl+1 to Ctrl+6 | Go to Analyses, Images, Phases, Charge, Mass balance, Run series. |
| F1 | Open this manual. |
| ? | Show this list in a small window, when no box is being typed in. "? all keys" in the status bar does the same. |

On macOS the Command key takes the place of Ctrl.

### Undo and redo

Every change to the project can be undone: a phase name, a tick, a typed composition, a cleared table, even loading another project (its file name then comes back too, so that Save writes it to its own file). Undo and Redo at the foot of the sidebar, or Ctrl+Z and Ctrl+Y, step back through the last 50 states and forward again; a button is grey when there is nothing to undo or redo. While the cursor is in a text box, Ctrl+Z undoes the typing in that box instead; click outside the box first to undo a project change. Undo does not touch files: a saved project stays as it was saved.

### Unsaved changes

Modalyx asks before it discards work. If the project has changes that are not saved and you close the window, open another project (also by dropping a project file on the window) or load an example, a small window offers three choices: Save first, Discard changes, or Cancel. It also asks before the window closes on a run series with a run that is in no file: one that was added with Add the open project before that project was saved.

Unsaved work also survives a crash or a power cut. While a project has unsaved changes, Modalyx keeps a copy of it, and when it did not end normally, the next start (without a file to open) brings that copy back and says so in the status bar. Press Save to keep it. A project that is saved or discarded leaves no copy.

![The question asked before unsaved changes are discarded](img/20-unsaved-changes.png)

## 4. Quick tour with the demo session

Modalyx carries a synthetic session made for practice. It holds 25 invented analyses of glass, olivine and clinopyroxene, a drawn BSE image, and the point positions. The truth is known: yields of 0.55 melt, 0.25 olivine and 0.20 clinopyroxene, with 20 % of the initial iron missing. The same files are in the repository under examples/demo_session.

1. Start Modalyx and press Demo session in the sidebar. The Analyses page lists 25 analyses, and the sidebar shows one image. The starting composition of the run is entered for you on the Charge page.
2. Press Accept suggestions for unassigned. Every analysis is named from the comment the operator typed at the probe (ol, cpx, glass), and the chemistry is checked against it; without a comment, the glass analyses would stay unnamed, because their chemistry also fits amphibole. Point 8, commented "ol crack", is named olivine but left unticked: its total of 95.6 wt.% is too low for olivine.
3. Choose Outliers and formula in the list beside the filter box. Two analyses are listed: point 8, already left out, and point 25, commented "ol rim?", an olivine with far less MgO than the others. Press its image button: it lies on a grain edge and mixes olivine and glass. The panel beside the image says the same from the chemistry: 2.80 cations per 4 O, where olivine has 3.
4. Back on Analyses, click its row and press Exclude in the bar above the table. Write the reason in the box beside the button. Set the list back to All analyses.
5. Press Build phase means. The Phases page opens with three columns: olivine, clinopyroxene and glass. (Had you skipped steps 3 and 4, Build phase means would stop and name the outlier first: with it in the olivine mean the balance shifts, and still reports Solved.)
6. Open Mass balance and press Calculate with Monte Carlo. The apparent Fe deficit is close to 20 %, and the modes of the Dry_MB fit are close to 54.4 melt, 25.4 olivine and 20.1 wt.% clinopyroxene. These are the true proportions on the volatile-free basis: the invented melt totals only 97.4 wt.%, and Dry_MB counts the mass without the missing part. Wet_MB, which counts it, gives close to 55, 25 and 20.

If you drop the folder examples/demo_session on the window instead of pressing the button, the result is the same except that the Charge page is empty: type the starting composition from the table below into its first column.

| Oxide | Starting composition (wt.%) |
|---|---|
| SiO2 | 47.525 |
| TiO2 | 1.000 |
| Al2O3 | 9.225 |
| Cr2O3 | 0.1165 |
| FeOT | 11.250 |
| MnO | 0.1625 |
| MgO | 18.750 |
| CaO | 10.4875 |
| Na2O | 1.665 |
| K2O | 0.275 |
| P2O5 | 0.110 |
| Other | 0.0625 |

To see the finished state without typing, open examples/demo_project.json with Open project. It holds the true phase compositions and the starting composition, and its balance is calculated when it opens.

## 5. Step 1: Analyses

The Analyses page is where the microprobe data come in, where each analysis gets a phase name, and where you decide which analyses feed the phase means.

![Analyses just after import](img/02-analyses-imported.png)

### Importing a JEOL session

Press Import JEOL session folder and choose the folder of the session, or drop that folder on the window. Modalyx looks through the folder and every folder below it.

| File | What is read from it |
|---|---|
| elem.qnt | The oxides measured at each point, in the instrument's order. |
| wt.qnt | The oxide mass percentages and the total of each point. |
| stg.qnt | The group, the sample name and the stage position (X, Y, Z in mm). |
| summary.qnt | The comment typed at the instrument and the date and time. |
| A picture with a .txt file of the same name | A BSE image with its magnification and stage position. |
| .ipr and _PosInfo.xml next to the picture | The pixel size and scan rotation, and the list of points placed on that image. |
| Pos_0001/data001.cnd and the like | The beam diameter of each point. |

Only quantified oxide mass percentages are read. Files that hold counts only are skipped: concentrations are never inferred from counts.

An analysis that is imported twice, for example through two exports of the same session, is kept once. The status bar says how many were skipped.

### Opening a table

Open table (CSV, Excel) reads a JEOL mass-percent CSV file, a point table exported from other microprobe software such as Cameca's, or any table that names the oxides in a header row or down its first column. Several files can be chosen at once.

Without a file, copy the cells in the spreadsheet, names of the oxides included, and press Ctrl+V on the Analyses page: the pasted table is read in the same way.

| File type | What is read |
|---|---|
| .csv, .tsv, .txt | A table separated by commas, semicolons or tabs, also Excel's Unicode Text. A decimal comma is read as a point. |
| .xlsx, .xlsm, .xlsb, .xls, .ods | Every sheet of the workbook that holds such a table. Analyses without a sample name get the name of their sheet. |

The header row must contain a SiO2 column. Capitals (SIO2(WT%)) do not matter. A table printed the other way round, as in most papers, with the oxides down the first column and an analysis in each further column, is turned before it is read: the row above the oxides gives the sample names, and a column headed SD or 1σ is left out. A value with its uncertainty, 40.12 ± 0.05 or 40.12(5), is read as 40.12, and so is one with a footnote mark (40.12*); a footnote letter after an oxide (SiO2a) does not matter either. When a table gives total iron (FeOT, Fe2O3T) beside FeO and Fe2O3, only the total is taken.

A table of element wt.% instead of oxides is converted to oxides, all Fe as FeO (SiO2 = 2.1393 Si, Al2O3 = 1.8894 Al, FeO = 1.2865 Fe, MgO = 1.6583 Mg, CaO = 1.3992 Ca, Na2O = 1.3480 Na, K2O = 1.2046 K, and the same for Ti, Cr, Mn, P, Ni, Ba, Sr); its columns must carry a weight unit (Si wt%, Si(Mass%)), because a bare Si may hold atom % or cations per formula unit, and the O column is left out. Element columns beside oxide columns are not read, so that nothing counts twice. Check the factors in the list of columns before the import. A sheet may hold several blocks, each under its own header row. Rows labelled Mean, Average, SD, Min, Max or Median are skipped, and so is any row with fewer than three oxide values, so a worked table with its statistics can be opened as it is.

Before anything is imported, the window Check the columns before import (Enter imports, Esc cancels) lists each column of the file that is read and what it is read as, for example SiO2 wt% as SiO2 (wt.%) or Point# as the point number. Below the list it names the columns that are not read, says how iron is treated when the file gives Fe2O3, and says when the total is summed because the file has no Total column. Stage positions are in mm; when the file holds values above 1000 they are taken as micrometres. The number of analyses and the first analysis with its total are shown at the top. A cell that holds text instead of a number (n.a., #VALUE!) counts as 0 when other rows have a number for that oxide: the window names such cells in amber, and their analyses are marked to review, with "no number" in the Outlier / formula column. Marks for below detection (bdl, n.d., a dash, <0.02) are zeros without a warning. Import adds the analyses; Cancel leaves the project as it was. With several files chosen, the window comes up once for each.

![The columns of a table, checked before the import](img/24-import-preview.png)

Only oxide columns are read as analyses: a formula such as SiO2 or Al2O3, with or without a wt% unit before or after it, also with lowered figures (SiO₂) as copied from a paper. An oxide that stands in two columns, for example measured and normalised to 100, is read from the first. Columns of element percentages, atomic proportions and beam conditions are ignored, except the beam (or probe) diameter, which gives the size of the circles on the Images page. These column names are recognised besides the oxides.

| Column name | Meaning |
|---|---|
| No., Nr., Number, Point, Pt., Point#, Point no., Point ID, Spot, Spot no., Analysis, Analysis ID or ID | The point number. A name instead of a number, such as ol-3a, is kept in the comment. Where numbers start again for each mineral, the second R10/1 is named R10/1 (2). |
| Sample, Sample name, Sample no., Sample ID, Name, Run, Run no., Experiment, Mount, Specimen or DataSet/Point | The sample name. With several of them, the one called Sample counts. An empty cell takes the name above it, as in merged cells. |
| Group | The group. |
| Date, Time, Date & Time, Acquisition date and similar | When the point was measured, in any usual order, or as a date cell of Excel. Where day and month cannot be told apart (05/01/2026), both readings are compared with the time of a picture. |
| Comment, Phase, Mineral, Mineral name, Label, Notes, Remarks, Description, Point name, Location, Domain or Texture | A free comment. Several of them are joined. |
| Total, Oxide total, Analytical total or Sum | The total as reported. A Sum far from the sum of the oxides (cations per formula unit) is not used. When it is missing, the oxides are summed. |
| X, Y, Z | The stage position in mm, or in µm when the header says so: X (mm), X (µm), Stage X or X-Pos. Without a unit, values above 1000 are taken as µm. Z may be missing. |

Names that stand one row above the oxides (Run, Phase, Oxides (wt%)) are read as well. A line that holds only the name of a phase (Olivine, Basaltic glass) over a block of analyses goes into their comments, unless a comment names a phase itself.

Rows that hold a statistic (Mean, Average (n = 5), Std. dev., 1SD, Min, Max, Median, n, LOD, Detection limit) are not imported, nor is a row of small numbers without any name under an analysis: those are its standard deviations. A row called Average glass is: papers give compositions that way.

Iron may be given as FeO, FeOT (also written FeO*, FeOtot, TFeO, ΣFeO or Total Fe as FeO) or Fe2O3; it is carried once as total FeO (Fe2O3 is multiplied by 0.89981). Do not give both FeO and FeOT for the same analysis. Oxides outside the fourteen components of the balance, such as NiO, ZnO or V2O3, are summed into Other for the balance; their own means are still reported for each phase (Minor analytes, section 7). Any of them can be given a balance row of its own (Minor oxides on their own rows, section 8).

> The reader for tables from other instruments was written from the usual layout of such exports and has been tested on synthetic tables only. Check the first import from a new instrument in the preview window and against the original file: the columns read, the number of analyses, the totals, and one or two rows.

### The columns

| Column | Meaning |
|---|---|
| Use | Ticked analyses enter the phase mean. |
| Spot | The image button opens the best image for this point; it is missing when no image contains the point. Then the sample name and point number. Hover to see the source folder, the time and the comment. |
| Total | The total as reported by the instrument, not normalised. |
| Total rule | Whether the total passes the rule for the chosen phase (see below). |
| Outlier / formula | The oxide in which this analysis stands apart from the other analyses of the same phase, and by how much (see Outliers below), or "formula" when the analysis does not fit the mineral formula of its phase (see Mineral names and the formula check). Empty for most rows. |
| Suggested (RockMin ID) | The phase group with the mineral of this composition, for example Clinopyroxene: diopside. The group is the phase named in the comment, if any (ol, cpx2, glass), otherwise the best chemical match; a phase in the sample name ("R12 melt", "cpx rim") decides between the phases the chemistry allows. Hover to read the evidence for every candidate. Press use to take it. |
| Phase | The name you give the analysis, chosen from a list. |
| Population | An optional label that splits one phase into groups, for example core and rim. |
| Reason / note | Why an analysis was excluded or kept. Saved with the project and written to the Excel file. |
| Mg# | 100 Mg / (Mg + Fe), molar, with all iron as FeO. |
| The oxide columns | The analysis as reported. |

Drag the line between two column titles to change a column's width. The titles stay in place while the rows scroll.

### Sorting, filtering and selecting

For a quick pass through many analyses, the keyboard works on the rows shown, as long as no box is being typed in:

| Key | Action |
|---|---|
| Up, Down | Select the row above or below; the table scrolls to it. |
| Space | Include or exclude the selected rows (all of them included: all excluded; otherwise all included). |
| A | Name the selected rows as their suggestion. |
| N | Go to the next analysis to review: unnamed, ambiguous between mineral and glass, or an included outlier or formula misfit without a Reason / note. |
| I | Open the image of the selected analysis on the Images page. |

Click a column title to sort the table by that column. Click again to reverse the order, and a third time to return to the order of import. A small arrow beside the title shows the direction.

The filter box above the table keeps the rows whose sample name, phase, suggestion, population, comment or note contains the text you type. The list beside it keeps one kind of row.

| Entry of the list | Rows shown |
|---|---|
| All analyses | Every row. |
| Unassigned | Rows without a phase name. |
| Ambiguous (mineral or glass) | Unnamed rows whose chemistry fits a hydrous mineral and a glass. |
| Outside the total rule | Rows marked in red in Total rule. |
| Outliers and formula | Rows with an entry in Outlier / formula. The link beside the list, for example "show the 4 to review", chooses it. |
| Included, Excluded | Rows with or without the Use tick. |

The line above the table says how many rows are shown; show all beside it clears the filters. Filtering and sorting change only what you see: every analysis stays in the project.

Click a row to select it. Ctrl-click adds a row to the selection or takes it out. Shift-click selects every row from the last one clicked to this one. A selected row that a filter then hides leaves the selection, so the bar acts only on rows that are shown. With rows selected, a bar appears above the table. Analyses can also be selected on a BSE image with the lasso (section 6).

| Control of the bar | What it does to the selected rows |
|---|---|
| Name as... | Gives them all the chosen phase name. |
| Include, Exclude | Ticks or unticks Use. |
| reason / note | Reason / note of the selected analyses, stored as you type: why they were excluded, or why a flagged analysis stays in. |
| population and Set population | Writes the label typed in the box into Population. Enter in the box does the same. |
| Clear selection | Deselects the rows. Nothing else changes. |

![The Outliers and formula filter: the cracked olivine, left out by its total, and the mixed spot, selected, with the bar for the selection](img/14-analyses-outliers.png)

### Outliers

Once analyses have phase names, Modalyx compares each analysis with the others of the same phase and population. An entry such as MgO low, z 5.2 in the Outlier / formula column means that the MgO of this analysis lies 5.2 robust standard deviations below the median of its group (a modified z-score, not wt.%). Beyond 99 the column says MgO far high or far low.

The measure is the modified z-score, 0.6745 x (value - median) / MAD, where MAD is the median of the absolute deviations from the median. An analysis is flagged when the score of any oxide exceeds 3.5 in either direction. Only oxides with a median of at least 0.5 wt.% are tested, and only groups of five or more analyses. The spread is never taken smaller than 1 % of the median, so that differences below microprobe precision are not flagged.

A flag is a prompt to look at the point, not a rejection. Typical causes are a beam that overlapped a neighbouring grain, a wrong phase name, or real zoning. Nothing is excluded automatically: decide after looking at the image, and write the reason in Reason / note.

### The chart

Chart shows a scatter plot of the rows currently in the table, coloured by phase. Choose the two axes from Total, Mg#, FeOT (all iron as FeO, whichever iron column the table has) and the oxides. Groups that should be separate, and single points that fall between groups, are easy to see here.

![The chart, with a mixed analysis selected](img/13-analyses-chart.png)

Click a point to select its row in the table; the point gets a white ring. Drag to move the view, hold Ctrl and scroll to zoom, and double-click to see all points again. Press Chart again to hide the plot.

Save SVG and Save PNG (600 dpi) write the chart as a figure (section 12). Save chart data writes the plotted points as a CSV table, one row per analysis with its phase and the two plotted values.

### Naming the phases

Suggestions are made in two steps. First the cations per formula unit are calculated and compared with the sites of each mineral; an analysis that fills them is that mineral, and anhydrous minerals are tried before hydrous ones. Then the RockMin ID mineral reference (Tiwari and Ghosh, 2026) ranks what is left: the analysis is compared, oxide by oxide, with the range that holds the middle 80 % of reference analyses of each mineral. The suggestion is evidence to review, not a decision. When the comment of an analysis names a phase in the usual short forms (ol, opx, cpx, grt, pl, kfs, sp, chr, mt, ilm, rt, qz, amp or hbl, bt, ap, cal, gl or glass, std) or in full, that phase is suggested first, because the operator saw the texture at the probe: the evidence then says whether the chemistry agrees, or asks you to check the point when it does not. The first word that names a phase counts, so "ol rim?" and "core ol" both read as olivine.

There are three ways to name an analysis.

- Accept suggestions for unassigned takes the first suggestion for every analysis that has no name yet.
- The use button in a row takes the suggestion for that row.
- The Phase list in a row lets you choose any phase, whatever was suggested.
- Name as... in the selection bar names every selected row at once.

A basaltic or andesitic glass has nearly the chemistry of an amphibole. When the first suggestion is a hydrous mineral and the second is glass, Accept suggestions leaves the analysis unnamed and the status bar counts these ambiguous analyses. Texture decides between the two: look at the point on the Images page. If they are glass, press Name ambiguous as glass, or press glass in a single row.

![Analyses after naming](img/03-analyses-assigned.png)

### Mineral names and the formula check

Beside the group, Modalyx names the mineral from its formula: diopside, augite or pigeonite; enstatite; forsterite; pyrope; bytownite; pargasite and so on, with the end-members (for example En 52 Fs 5 Wo 43). Means are still built on the group, because one phase of a charge can straddle a name boundary: a clinopyroxene that is diopside at one point and augite at the next is one phase.

The formula also tells a crystal from quench growth. A quench crystal or a spot that overlaps two phases does not fill the sites of the mineral it is named as. Such an analysis carries the word "formula" in the Outlier / formula column; hover to read the cation sum beside the ideal one. The Outliers and formula list beside the filter box, the N key, the number to review and the question before Build phase means include these analyses. The check needs no reference data, so it holds for any composition. It cannot find a quench crystal that is itself stoichiometric: a quench olivine is an olivine, and only its texture and composition set it apart. The warning never excludes an analysis.

### How far the suggestions can be trusted

The suggestions were tested on published analyses with a known phase. The figures give the percentage for which the first suggestion was the published phase, and for which it was anywhere in the list.

| Published analyses | Number | First suggestion right | In the list |
|---|---|---|---|
| Experiments (LEPR): olivine | 2632 | 95.8 | 96.2 |
| Experiments: orthopyroxene | 1766 | 97.6 | 98.7 |
| Experiments: clinopyroxene | 3269 | 88.6 | 95.7 |
| Experiments: garnet | 1824 | 86.7 | 89.3 |
| Experiments: plagioclase | 1882 | 97.6 | 98.8 |
| Experiments: amphibole | 517 | 89.7 | 94.6 |
| Experiments: biotite | 200 | 93.5 | 97.0 |
| Experiments: alkali feldspar | 390 | 55.1 | 57.4 |
| Experiments: liquids | 2079 | 90.0 | 98.6 |
| Natural (PetDB): olivine | 3965 | 97.6 | 97.8 |
| Natural: orthopyroxene | 3946 | 96.2 | 97.6 |
| Natural: clinopyroxene | 3908 | 94.8 | 96.2 |
| Natural: garnet | 3943 | 99.1 | 99.1 |
| Natural: plagioclase | 3938 | 97.9 | 98.2 |
| Natural: amphibole | 3934 | 88.6 | 94.5 |
| Natural: spinel | 3664 | 95.6 | 95.6 |
| Natural: magnetite | 3463 | 98.4 | 98.4 |
| Natural: ilmenite | 2504 | 92.6 | 92.8 |
| Natural glasses | 8000 | 99.0 | 100.0 |

The experiments are the independent test; some of the natural analyses may also be in the RockMin ID reference. The tables were used as published, errors included: many of the alkali feldspars, for example, are listed without Al2O3. So roughly one suggestion in ten to twenty is wrong, and some always will be, because chemistry alone cannot tell everything:

- A melt can have the composition of a pyroxene or an amphibole. The glass is then in the list, not always first.
- Polymorphs share one composition: coesite is suggested as quartz, ringwoodite as olivine, bridgmanite mostly as orthopyroxene.
- Minerals without a group of their own in the list take the name of the nearest one.

Read the suggestion together with the formula check, the operator's comment and the texture on the image.

### The total rule

For nominally anhydrous minerals (olivine, pyroxenes, garnet, feldspars, spinels and similar) the reported total must lie between 98.5 and 101.5 wt.%, both limits included. An analysis outside this range is marked in red and is not ticked automatically.

No total threshold applies to hydrous minerals, carbonates, glasses, melts and quench aggregates, because their totals are legitimately low. These are never rejected on total.

Naming an analysis ticks Use when its total passes the rule or when no rule applies. You can always tick or untick by hand; write the reason in Reason / note.

### Populations

Type a label in Population to keep groups of one phase apart. Analyses named Olivine with the populations core and rim give two phases, Olivine (core) and Olivine (rim). Leave the box empty to pool all analyses of a phase.

### Secondary standards

A reference material measured with the session, for example a mineral or glass standard run as an unknown, is named Standard in the Phase column. Such an analysis is never ticked by the naming and never enters a phase mean, even when Use is ticked by hand. Its Population is the name of the standard, so several standards can be kept apart.

While any analysis is named Standard, the box Secondary standards appears above the table. For each standard it lists the measured mean and standard deviation of every component. Type the accepted composition in the Reference column to see two checks, or open Paste a reference composition under the tables, paste the composition copied from a spreadsheet or a certificate, and press Fill with the name of the standard.

| Column | Meaning |
|---|---|
| Recovery (%) | 100 × measured mean / reference. |
| First to last (%) | The last analysis minus the first, in % of the reference: a sign of drift through the session. The analyses are ordered by their time, then by sample and point number. |

Where the reference is at least 1 wt.%, a deviation within 2 % is shown in green, within 5 % in amber and beyond that in red. Below 1 wt.% the values are not coloured, because the relative error of the probe is large there. These limits are a guide for the eye, not an acceptance rule of any laboratory. The reference compositions are saved with the project. Copy standards table (Markdown) puts the table on the clipboard, and the Excel workbook has it on the sheet Standards.

![Recovery of a secondary standard against its reference composition](img/25-secondary-standards.png)

### Building the phase means

Build phase means averages the ticked analyses of each phase (and population) and opens the Phases page. A mean renamed there (Melt for Silicate glass/melt) keeps its name and settings when the means are built again. The mean is the arithmetic mean, and the standard deviation of each oxide is kept for the Monte Carlo calculation.

When ticked analyses are outliers of their phase, do not fit its formula or have a cell without a number, and have nothing in Reason / note, Build phase means first names them and asks: Show them lists them with the Outliers and formula filter, Build anyway builds the means with them, Cancel does nothing. An outlier left in a mean does not make the balance fail: the fit can still be Solved, with a small residual, and wrong modes. The Outlier / formula column gives the oxide that sets the analysis apart and its modified z-score (beyond 3.5 is an outlier; far high or far low means off the scale).

Pressing the button again after changing names or ticks rebuilds the means. Phases you typed in by hand on the Phases page are kept; the settings of a rebuilt phase (in the balance, restore Fe, target k, domain) are kept as well.

Clear analyses removes all analyses, images and image verdicts from the project, after a question; Undo brings them back. Phases already built stay.

The buttons above the table keep their places: one that does not apply (Name ambiguous as glass when no analysis is ambiguous, or every button before analyses are loaded) is greyed out, not removed.

## 6. Step 2: Images

The Images page shows where each analysis sits on the BSE images, so that a name can be checked against texture. In the web version the images of a session folder are shown while the page stays open.

![The image viewer with a point selected](img/04-images.png)

### What the viewer needs

A picture (bmp, tif, jpg or png) is used when a JEOL text file of the same name lies next to it and gives the magnification and the stage position of the image centre. Two more files refine it when present: the .ipr file gives the pixel size and the scan rotation, and the _PosInfo.xml file names the points that the operator placed on that image, each with the small offset between its stage position and the mark the instrument drew.

Each analysis is drawn as a circle of the beam diameter, to scale, so that the circle covers the area that was measured. The diameter is read from the condition files of the session folder (Pos_0001/data001.cnd), or from a beam or probe diameter column of a table. Where neither gives it, type it in the beam box above the picture. A beam too small to be seen at the zoom shown is drawn at the smallest visible size.

A linked point is drawn where the instrument drew its mark: the stage position plus that offset. Measured against the instrument's own point screenshots of 34 point sets, the points lie a median of 0.6 micrometres from the marks (6 micrometres when the offset is left out).

The instrument often saves the same frame twice, for example as ZTR_1.tif and as image003.bmp, and writes the position file beside only one of them. Modalyx recognises the two as one frame (same centre, magnification, rotation and session) and shows the linked points on both.

Without an .ipr file the pixel size is taken from the magnification: 120000 / (magnification x image width in pixels) micrometres per pixel.

A picture from another instrument, or one without its text file, can be placed by hand. Choose it with Open table on the Analyses page, with Add a picture on the Images page, or drop it on the window (PNG, TIFF, JPEG or BMP). It opens on the Images page with a row under the toolbar: type the stage X and Y of the picture's centre in mm and the width of its field in micrometres, as the instrument gave them. The whole picture is taken as the field, so crop a label bar off first. The points are placed from the stage X and Y of the analyses (a table needs stage columns). If they sit mirrored, tick mirror X or mirror Y: instruments differ in the direction of the stage axes, and the photo check (below) tells which setting puts the points on their grains. Opened again, the picture keeps what was typed.

### Two kinds of evidence

Modalyx keeps two questions apart for every point and image.

- The acquisition link: does the position file of this image name this point?
- The calibrated position: does the stage position of the point fall inside the area of the image?

| Marker | Meaning |
|---|---|
| Green circle, full line | Named by the position file of this image and inside the field. The strongest evidence. |
| Yellow circle, dashed | Inside the calibrated field, but not named by the position file. |
| Grey circle, dotted | Inside the field by coordinates, but analysed more than 12 hours before or after the image was taken. Probably another mount at the same stage position. A run through midnight counts as one session. |
| White ring | You confirmed that the point belongs to this image. |

The three kinds differ in line as well as colour, so they can be told apart without colour vision and on a grey printout.

A warning appears above the image when points are named by the position file but fall outside the field. That means the stage calibration or the link needs a look.

### Checking the positions against the photo

A BSE image is brighter where the mean atomic number is higher. Modalyx uses this to check the positions: it calculates the mean atomic number of each analysed mineral and compares it with the grey level of the photo under its circle. The line above the picture gives the rank correlation, 1 when the brighter spots are always the heavier ones. Where a scan rotation is recorded, the same number for the other reading of the rotation is given too, and a warning appears when that one fits better. The button beside the warning, Use the other rotation setting, switches to it.

The check needs nothing but the photo and the analyses, so it works on data from any session. On the mineral images of five experiments of one laboratory it gave 0.71 to 1.00 in all but one case. The exception, 0.35, was one of two photos of the same field; the other gave 0.86. With the wrong rotation it fell to between -0.05 and 0.12 on the images where the rotation moves the points to other grains.

Read it with care. Melts are left out, because quench crystals are finer than the spot. No number is given when there are too few minerals or their compositions are too alike. A shift of a few micrometres inside one large grain changes nothing in the number, so the check finds points on the wrong grain, not small offsets.

### The controls

| Control | What it does |
|---|---|
| Image list | Chooses the image. Each entry shows the magnification and how many points are linked or in the field. |
| zoom and fit | Enlarges or reduces the picture; fit shows the whole image again. A picture with more pixels than the graphics card takes is shown reduced. Hold Ctrl and scroll, or use two fingers on a touch screen, to zoom at the pointer. Scroll to move around an enlarged image. |
| mirror X, mirror Y | Flips the direction in which stage X or Y runs across the picture. The default suits the JEOL JXA-8530F. Change it only if landmarks show that your instrument is set up the other way. |
| rotation: as recorded, reversed, not applied | Shown for rotated scans. Some sessions record a scan rotation that the microscope did not apply; Modalyx finds these itself (see the note below) and sets not applied for them. Change the setting only when the points of a rotated image still sit turned about its centre, for example in the resin beside the charge. The choice is made for every image of the same day with the same recorded rotation, and is kept. |
| linked points only | Ticked at the start. Shows the points that the image's position file names, and hides the yellow and grey ones. An image with no linked points (an overview, say) shows the points of its own session that fall in its field and that no other image names, and a note beside the box says so: a point that the position files place on another image is not drawn on a picture that has nothing to do with it. Untick it to see every analysis whose stage position falls in the field, other sessions included. |
| colour by phase | Colours the points by the phase they are named as, with the names and colours listed under the picture. A point named olivine that sits on glass then stands out. The line still shows how the point was placed: full linked, dashed in the field only, dotted another day. |
| beam | Shown when the files do not give the beam diameter. Type it in micrometres; 0 draws small circles. Diameters read from the files are given in the line below the picture settings, for example "1 to 10 µm, read from the files". |
| remove stray points, restore removed | Takes the yellow and grey points now shown that you have not confirmed off this image, or puts them back. The analyses stay in the project and on the other images, and Undo brings the points back as well. |
| tool: pick, ruler, lasso | What the mouse does on the picture. pick selects a point and drags an enlarged picture; ruler and lasso are described under Measuring and selecting below. |
| brightness and contrast | Change how the picture is shown: contrast stretches the grey levels about mid-grey, brightness shifts them. |
| auto | Sets brightness and contrast so that the darkest and brightest 1 % of the picture reach black and white. Useful for flat, grey images in which the phases are hard to tell apart. |
| reset | Returns to the picture as stored. |
| to check: previous, next | Shown when analyses are outliers or do not fit the formula of their phase (section 5). The N and P keys do the same. The number counts all flagged analyses; "to review" beside it counts those still included and without a Reason / note, as on the Analyses page. Each press selects the next flagged analysis and shows the image it lies on, so every one can be judged where it sits. The status bar names the analysis and what sets it apart. |
| Save annotated SVG, Save annotated PNG | Writes the whole image with everything drawn on it (see below). |

Brightness and contrast change the display only. The image file is never altered, and the settings are not part of the project.

![The same image after auto: the phases separate clearly](img/15-image-levels.png)

A scale bar in the lower left corner of the picture gives the size of the field. Its length is a round number of micrometres (or millimetres) taken from the pixel size of the image, and it follows the zoom.

> The scan rotation is read from the image's .txt sidecar. The direction was checked against the instrument's own point screenshots and by matching close-up images to the overview of the same charge. In some sessions the rotation in the .txt was not applied by the microscope. Modalyx recognises such a session in two ways: the .ipr file of one of its images gives a rotation of 0, or the marks the operator set by hand lie far from the stage positions with the rotation and close to them without it. Every image of that session with the same recorded rotation is then placed without the rotation. On such an image a hand-set mark is kept when it lies within 20 micrometres of the stage position; a mark further away, or a point that was never adjusted, is drawn at its stage position, where the beam was.

### Measuring and selecting

![A ruler drawn across the image](img/22-image-ruler.png)

Choose ruler and drag across the picture to measure a distance, for example a grain size or the width of a reaction rim. The length is shown at the middle of the line in micrometres (or millimetres), from the pixel size of the image, with a number in front. Up to three distances are kept for each image; a fourth replaces the oldest, and clear rulers removes them. They are saved with the project.

Choose lasso and draw an outline around a group of points. On release, every analysis drawn inside the outline is selected, and the bar of the Analyses page appears above the picture: Name as..., Include, Exclude and Set population act on all of them at once, and Remove the N selected from this image (or the Delete key) takes them off this picture only. This is the quick way to name the analyses of one grain or one layer. Hold Ctrl or Shift while drawing to add to the selection. The status bar says how many analyses were inside.

Switch back to pick to click single points.

### Saving the annotated image

Save annotated SVG and Save annotated PNG write the calibrated frame, whatever the zoom, with the analysis points as circles of the beam diameter, their numbers, the scale bar, the measured distances and a legend strip under the picture that also states the beam diameter. The label bar of the instrument is left out, because its scale and magnification are given again. Numbers are placed clear of the circles and of each other. Brightness and contrast are applied as shown. Points you have rejected are left out, and linked points only is respected. With colour by phase ticked, the points take their phase colours and the legend names the phases. A legend too long for one line continues on a second, and the strip grows to hold it.

| Format | Use |
|---|---|
| SVG | The marks stay vector drawings over the photo, so they can be moved, recoloured or relabelled in a drawing program. |
| PNG | One picture of the photo at its own resolution or finer, at least 300 dots per inch at 180 mm, the width of a journal page. |

### Working with a point

Hold the pointer over a marker to read the analysis: its name, phase, total, Mg number and SiO2, MgO and FeOT. Click a marker. The panel on the right shows the analysis and lets you act on it without leaving the image. The same analysis becomes the selected row on the Analyses page.

- The phase list and the use button name the analysis, exactly as on the Analyses page.
- Include in the phase mean is the same tick as Use.
- Reason / note is the same note as on the Analyses page.
- On the image shown: Belongs here confirms the point (white ring); Remove from this image, or the Delete key, takes it off this image only, and Restore to this image puts it back. A box appears for the reason. The Delete key also removes every point of a lasso selection.
- The oxide table shows the analysis.
- Images lists every other image that contains the point. Click one to switch to it.

Verdicts are yours. They are stored separately from the automatic evidence, saved with the project and written to the Images sheet of the Excel file, so a reader can see both.

From the Analyses page, the image button in a row opens the best image for that point: an image that names the point first, otherwise the image with the highest magnification that contains it.

## 7. Step 3: Phases

The Phases page holds one column per phase. These compositions are what the mass balance uses.

![The Phases page after building the means](img/05-phases.png)

### The rows

| Row | Meaning |
|---|---|
| Name | The name used in the results. Edit it freely. |
| Type | The phase class. It decides which mineral formula is calculated and whether the phase counts as a melt. |
| Domain / status | A note such as layer, reaction zone, relict or quench. It is recorded with the result and not used in the calculation. |
| In the balance | Untick to leave a phase out of the mass balance without deleting it. |
| Melt (Fe/Mg reference) | Selects the one phase that serves as the melt for Fe restoration. |
| Restore Fe | Whether lost iron is given back to this phase in the restoration. |
| Target k | Optional. Fixes the ratio (FeOT/MgO of the phase) / (FeOT/MgO of the melt) instead of taking it from the measured compositions. |
| Analyses (n) | The number of analyses in the mean, or entered for a typed composition. "edited by hand" means that a value was typed over the mean: that value has no standard deviation, Monte Carlo keeps it fixed, and the copied table and the workbook say so. Hover to list the points; click to see exactly these on the Analyses page. "2 to review" under the number means that two of them are outliers or formula misfits without a Reason / note: click it to list them. "build again" means that analyses of the mean were included, excluded or named as another phase since it was built: click it to build all phase means again, as Build phase means on the Analyses page does. |
| Minor analytes | Shown when the analyses hold oxides outside the fourteen components, such as NiO: the mean, the standard deviation and the number of analyses of each ("not detected" where every analysis reports zero). They are reported here, in the CSV report and on the Final sheet of the workbook. In the balance they stay together in Other, unless one is given a row of its own. |
| NiO (own row), and others | One row for every minor oxide that has its own balance row (section 8). Build phase means fills it from the analyses; for a phase entered by hand, type the value. The amount is part of Other. |
| SiO2 ... CO2 | The composition in wt.%. Hover over a value to see its standard deviation. |
| Total | The sum of the column. Amber when no real analysis of this phase has such a total (above 105 wt.%; below 85 for anhydrous minerals, 75 for hydrous minerals and glass): the Fit tile then says Check. |
| Mineral | The mineral name of the mean composition (its end-members are in the Formula row), with "check formula" when it does not fit the formula of its type (section 5). |
| Formula | The mineral formula on the usual oxygen basis. Hover for the full line, which for pyroxenes, garnets and spinels ends with the Fe3+/total Fe estimated from stoichiometry. |
| Remove | Deletes the phase. |

Copy table, above the table, puts the phase compositions on the clipboard in the format chosen beside it (Markdown, LaTeX, or Excel, Word), as mean +/- 1 SD, with the number of analyses in the column heading (and "edited by hand" when a mean was changed), ready to paste into a manuscript. The format stays for every Copy button until the window is closed. The LaTeX table uses the booktabs rules. The Excel, Word version is separated by tabs: it pastes as a table into Excel; in Word, select the pasted lines and choose Insert, Table, Convert Text to Table.

### Classification diagrams

Below the table, Classification diagrams shows up to three diagrams, each with the analyses as small points and the phase means as large ones, and names the field each mean falls in:

![TAS diagram of the demo session: the glass mean and the starting bulk both fall in the basalt field](img/26-classification-diagrams.png)

- Total alkali-silica (TAS), for phases of a silicate melt class: SiO2 against Na2O + K2O, recalculated to 100 wt.% volatile-free, with the fields of Le Bas et al. (1986), labelled with their symbols (Pc picrobasalt, B basalt, O1 to O3 basaltic andesite to dacite, R rhyolite, S1 to S3 trachybasalt to trachyandesite, T trachyte, U1 to U3 tephrite to tephriphonolite, Ph phonolite, F foidite). Tephrite and basanite, and trachyte and trachydacite, share a field. A rock name for an experimental glass is a guide for comparison with natural rocks, not a classification.
- Pyroxene quadrilateral, for orthopyroxene and clinopyroxene: Wo, En and Fs from Ca, Mg and Fe + Mn in mol%, with the fields of Morimoto (1988). All iron is counted, as Morimoto does.
- Feldspar ternary, for plagioclase and alkali feldspar: An, Ab and Or from Ca, Na and K, with the names of Deer, Howie and Zussman (1992).

When the charge is weighed in on the Charge page, the starting material is a diamond on TAS, so the melt can be read against what was loaded. It is left out when the loads are solved from the chemistry. A composition on a field boundary, or an end-member such as pure diopside or Or 100, takes the name of the field it touches.

The pyroxene fields apply to Ca-Mg-Fe pyroxenes only. A pyroxene with Q/(Q + J) below 0.8 (Q = Ca + Mg + Fe, J = 2 Na; Morimoto, 1988), such as omphacite or aegirine-augite, is still plotted but reported as Na-rich, outside the fields, not given a quadrilateral name.

Hover a point to see the analysis, its phase and its values. A diagram appears when the project has a phase of its kind. Each can be saved as SVG or PNG like the other charts, and Save chart data writes a CSV table of every analysis and phase mean with its values and field.

### Ferric iron from stoichiometry

The microprobe measures total iron. For pyroxenes, garnets and spinels (Mg-Al spinel, chromite, magnetite series) Modalyx estimates the ferric part after Droop (1987): with all iron taken as FeO, a mineral that holds ferric iron shows more cations than its formula allows, and Fe3+ = 2X (1 - T/S) per X oxygens, where T is the ideal number of cations and S the number found.

| Mineral | Oxygens X | Cations T |
|---|---|---|
| Pyroxene | 6 | 4 |
| Garnet | 12 | 8 |
| Spinel | 4 | 3 |

The value is shown on the Formula line and on the Mineral formulae sheet of the workbook. It assumes full sites, no vacancies and a complete analysis, and it is sensitive to small errors in SiO2: treat it as an estimate. The mass balance does not use it; iron is always balanced as total FeO.

### Entering a phase by hand

Add phase (direct entry) adds an empty column. Type the name, choose the type and enter the composition. Use this for a phase analysed elsewhere, for a published composition, or for a fluid entered as its own phase. To fill such a column at once, open Paste a composition above the table, paste the composition copied from a spreadsheet or a paper (as on the Charge page, section 8), and press Fill with the name of the phase. The Fill buttons are offered for directly entered phases only: the mean of a phase built from analyses belongs to those analyses.

Enter iron as FeOT, total iron as FeO. If you have FeO and Fe2O3, FeOT = FeO + 0.89981 × Fe2O3.

Leave H2O and CO2 at zero when they were not measured and work on the dry basis (section 11).

### The melt and the target k

The restoration needs one melt as the reference for the Fe/Mg ratio. When the means are built, the first phase of a melt class is selected; change it with the round button in the Melt row.

Use Target k only with an independent reason, for example an exchange coefficient from the literature for your pressure and temperature. Tick the box and enter the value. Without it, k is the measured ratio, which assumes the iron loss did not disturb the Fe/Mg exchange between the phase and the melt.

## 8. Step 4: Charge

The Charge page describes the run and what was loaded.

![The Charge page](img/06-charge.png)

### Run

Run ID, pressure, temperature, duration, capsule alloy, inner liner, sample-metal contact and notes are free text. They are written to the report and the Excel file. They do not enter the calculation.

> The capsule material alone does not show where iron went. A capsule assay is the independent test.

### Charge geometry

| Geometry | Starting materials | Use it for |
|---|---|---|
| Single charge (A) | One | A homogeneous starting mix. |
| Layered (A \| B) | Two | Two layers. |
| Sandwich (A \| B \| A) | Two | A middle layer between two layers of the same material. |
| Sandwich (A \| B \| C) | Three | Three different layers. |

With more than one material, tick Loaded masses were weighed and enter the mass of each layer, from top to bottom, in any one unit. Equal layer thickness does not mean equal mass.

If the masses were not weighed, untick the box. Modalyx then solves the load fractions from the chemistry together with the phase yields and reports the range the data allow (section 10).

### Starting compositions

Enter the composition of each starting material as loaded, in wt.%. Tab goes to the next box with its old value selected, so a column can be typed without the mouse. A total below 90 wt.% is drawn in amber. A decimal comma is read as a point; a negative number or one that cannot be read leaves the old value. The two columns on the right are calculated: the whole-charge bulk, and the same on a dry basis.

Include the H2O and CO2 of volatile-bearing starting materials here. Wet loads are converted to dry inventories before the layers are mixed, so a wet layer and a dry layer combine correctly.

### Uncertainty of the starting composition

To fill a column at once, open Paste a composition under the table, paste the column of a starting material copied from a spreadsheet (a column with the oxide names beside the numbers, a row of names over a row of values, or bare numbers in the order of the table, SiO2 to CO2; a decimal comma is read too; a total or Mg# is passed over, and a line that names no oxide is refused), and press Fill with the name of the material. Check the values in the table afterwards.

Open Uncertainties for Monte Carlo (1 SD) under the table to enter how well the starting materials are known: one standard deviation for each oxide of each material, in wt.%, and for layered charges the weighing error of each layer mass, in the unit of the masses. Zero means exact. The Monte Carlo calculation (section 9) then varies the starting bulk as well as the phase compositions.

When the load fractions are solved from the chemistry there is no weighed bulk to vary, and the starting bulk stays fixed.

### Minor oxides on their own rows

Oxides outside the fourteen components, such as NiO, ZnO or V2O3, are normally balanced together in the Other row. An oxide that one phase concentrates can tell the balance more when it has a row of its own: nickel, for example, sits almost entirely in olivine.

![NiO given a row of its own in the starting composition](img/23-minor-oxide-row.png)

Under the table of starting compositions, type the name of the oxide and press Add row, or press one of the + buttons, which offer the minor analytes measured in the phases. A new row appears at the foot of the table. Enter how much of the oxide each starting material holds. remove takes the row away again.

Three things follow.

- The Phases page gets a row for the oxide. Build phase means fills it with the mean of the analyses that report it. For a phase entered by hand, type the value; a phase left at zero is taken to hold none.
- Fit settings on the Mass balance page lists the oxide after CO2, with a tick and a scale. Ticked, the oxide is a fitted row of Wet_MB, Dry_MB and the closed comparator. Unticked, it is not fitted and only its residual is reported. The two selected-oxide fits never fit it.
- The residual chart, the residual table and the reports show the oxide as a row.

The amount stays part of Other in every composition, so that totals do not change: Other must include it, in the starting materials and in the phases. When the oxide is fitted, the Other row balances what is left of Other. A note under the fit warns if a composition lists more of the oxide than its Other holds.

A minor oxide at a few tenths of a percent has little weight beside SiO2 at fifty. To let it count, give it a smaller Scale in Fit settings, of the order of its analytical uncertainty. In the Monte Carlo calculation the value of such a row in a phase varies with the uncertainty of its mean (its SD over the square root of the number of analyses; the SD itself for single-analysis draws). It is drawn apart from the major oxides.

Use a row of its own only when the oxide was measured in the starting material and in every phase that holds an appreciable amount of it. A value that is missing counts as zero and will pull the balance.

## 9. Step 5: Mass balance

Press Calculate. The page shows the headline numbers, the phase proportions, a comparison of five fits, the Fe restoration and, on request, the Monte Carlo intervals and the CIPW norm of the melt.

![Headline numbers and phase modes](img/07-results.png)

### The headline numbers

| Tile | Meaning |
|---|---|
| Apparent Fe deficit | Iron missing from the phases, as a percentage of the iron loaded. Below it, grams of Fe per 100 g of starting material. A negative value is an apparent gain. |
| Sum of yields | The total mass of the phases per unit mass loaded. 1.000 means the fitted oxides are fully accounted for. |
| Fit RMSE | The root-mean-square misfit of the fitted oxides, in wt.%. Oxides that are zero in the starting material and in every phase are not counted: they fit exactly whatever the proportions. |
| Fit | The fit used for the headline and whether it solved. |

The bars below are the retained phase modes: the yields scaled to sum to 100 wt.%.

Pin as baseline keeps the results shown. After a change and Calculate (an analysis left out, a phase added, another fit), a line under the tiles gives the change from the baseline: Fe deficit in % points, sum of yields, RMSE and the mode of every phase in wt.%, with phases that are new or gone. unpin removes it. The baseline is kept for the session only, not in the project file.

### How the balance works

For each fitted oxide, the starting composition must equal the sum of the phase compositions multiplied by their yields. The yields are found by least squares and cannot be negative. Iron is never fitted. The sum of the yields is not forced to one, because a charge that lost material should not be made to close.

The Fe deficit follows afterwards: D = FeOT loaded − sum of (yield × FeOT of each phase). As a percentage, 100 × D / FeOT loaded. As elemental iron, D × 55.845 / 71.844.

### The five fits

The comparison table gives every quantity for five fits side by side. Agreement between them is the first test of a result.

![Comparison of the five fits](img/08-comparison.png)

| Fit | What it does |
|---|---|
| Wet_MB | Uses the compositions as entered, including H2O and CO2. |
| Dry_MB | Scales the twelve dry oxides of every composition to 100 first, then leaves iron out. |
| Selected_raw | Fits only the oxides ticked under Subset, as entered. |
| Selected_norm | Scales the chosen subset to 100, solves for proportions that sum to one, and converts them back to yields. |
| Closed, Fe included | Fits iron as well and forces closure. It is a comparison only: a fit that is made to close cannot test for a deficit. |

| Row | Meaning |
|---|---|
| Status | Solved; inspect fit, or the reason the fit is weak: Too few oxides, or Phases not resolved. The tile and the table show Check instead of Solved when RMSE is above 1 wt.%, the sum of yields is outside 0.7 to 1.1, the phases hold more than twice the iron loaded, or two phases have the same name: look for a mistyped starting composition or a missing phase, and rename the second phase. These limits catch gross errors only. |
| Basis | Wet or dry. |
| Fe deficit | As a percentage of the iron loaded, as g FeO equivalent per 100 g, and as g Fe per 100 g. |
| Sum of yields | As in the tile. |
| Weighted SS and RMSE | The misfit of the fitted oxides. |
| Fitted oxides / phases | The number of equations and unknowns. |
| Gram determinant | How independent the phase compositions are. A value near zero means two phases, or a combination of phases, are too alike to be told apart. |
| Mode and yield of each phase | The result. |

Notes under the table are specific to your project, for example that a wet balance treats the entered H2O and CO2 as measured.

### Oxide residuals

Below the comparison, a bar chart shows the residual of every oxide for the fit that feeds the headline: the calculated value minus the loaded value, in wt.%. Purple bars are fitted oxides; a good fit keeps them near zero. The orange bar is an oxide that was not fitted. For FeOT that bar is the Fe deficit itself, so it points down when iron is missing.

![Oxide residuals and Fe restoration](img/17-residuals.png)

A large purple bar in one oxide points at a missing phase, a wrong phase composition or a starting composition that is off.

Click a bar to see where that oxide sits: a table under the chart lists, for each phase, its content of the oxide, its yield and the product of the two, which is what the phase contributes to the calculated bulk. Show on the Analyses chart opens the scatter of the Analyses page with that oxide on the vertical axis.

Save SVG and Save PNG (600 dpi), under the chart, write it as a figure (section 12). Save chart data writes the loaded, calculated and residual values of every oxide. An oxide that neither the charge nor the phases hold is left off the figure.

Oxide residuals as a table, under the chart, opens the same numbers for all five fits. An asterisk marks the oxides that were fitted.

### Fit settings

Open Fit settings above the Calculate button to change what is fitted.

| Setting | Meaning |
|---|---|
| Basis of the selected-oxide fits | Whether Selected_raw and Selected_norm work on the dry or the wet compositions. |
| Fit used for restoration and Monte Carlo | Which of the first four fits feeds the headline, the restoration and the Monte Carlo calculation. |
| Full fit | The oxides fitted by Wet_MB and Dry_MB. Iron is never fitted. |
| Subset | The oxides fitted by Selected_raw and Selected_norm. Choose well-measured oxides that the phases share out differently, typically SiO2, Al2O3, MgO, CaO and Na2O. |
| Scale (wt.%) | The weight of each oxide: its misfit is divided by this value. A smaller value makes the oxide count more. |
| Rows after CO2 | Minor oxides that have rows of their own (section 8): whether each is fitted, and its scale. |
| Monte Carlo draws and Seed | The number of random repeats, and the number that makes them repeatable. |
| Load-fraction tolerance | How much worse than the best fit a set of load fractions may be and still count as allowed (section 10). |
| Melt Fe3+/total Fe | The fraction of the melt's iron taken as ferric. It is used for the CIPW norm and for the Fe2+-corrected K_D of the restoration table. |
| Monte Carlo draws single analyses | Changes what the Monte Carlo calculation measures (see Monte Carlo uncertainty). |
| Recalculate when the inputs change | Keeps the results on this page up to date without pressing Calculate. |

![Fit settings](img/16-fit-settings.png)

The scales decide which oxides the fit follows. With 1.00 everywhere an error of 0.1 wt.% counts the same in SiO2 and in K2O, so the abundant oxides, whose errors are larger in wt.%, carry most of the result. That suits analyses whose errors are similar in wt.% and keeps a poorly measured minor oxide from steering the fit. To let each oxide count by its relative error instead, type its expected error as the scale, for example 1 % of its value in the starting composition. Where the phases are distinct the two choices agree; where they do not, the proportions are not well determined (section 17 shows both on published experiments). Modalyx repeats the fit that feeds the headline with every scale at 1 % of the starting composition (at least 0.01), and load fractions solved from the chemistry are solved again with those scales; when a phase changes by more than 5 wt.%, a note under the comparison table says so and gives both values.

When an input changes after a calculation, a yellow line reminds you to press Calculate again. With Recalculate when the inputs change ticked, the page recalculates by itself as soon as you finish an edit of the phases, the charge or these settings. The Monte Carlo calculation is repeated only if the last calculation included it. The setting applies to the current sitting and is not saved with the project.

### Fe restoration

The restoration answers a what-if question: if the missing iron were put back, and each phase kept its Fe/Mg relation to the melt, what would the phases and their proportions be?

For each phase, k = (FeOT/MgO of the phase) / (FeOT/MgO of the melt). Modalyx finds the melt FeOT/MgO at which the phases together hold exactly the iron that was loaded. All other oxides stay as measured.

| Column | Meaning |
|---|---|
| k (total Fe) | The ratio used for the phase: measured, or your Target k. |
| K_D (Fe2+-Mg) | k divided by (1 - melt Fe3+/total Fe): the exchange coefficient counted with ferrous iron only. Equal to k while Melt Fe3+/total Fe is zero. |
| Equilibrium K_D | For olivine, orthopyroxene and clinopyroxene: whether K_D (Fe2+-Mg) lies within, below or above the published range for equilibrium with a melt. Empty for other phases. |
| Measured FeOT, Restored FeOT | Before and after. |
| Fe added per old mass | The FeO added to one unit of the phase. |
| Measured mode, Restored mode | The proportions before and after. |

The status reads Conditional restoration when iron is added, and Redistribution, not addition when the deficit is zero or negative.

### The equilibrium check

The k of a mineral is its Fe-Mg exchange coefficient with the melt, K_D = (Fe/Mg of the mineral) / (Fe/Mg of the melt), calculated here with total iron. Experiments give narrow ranges for K_D at equilibrium.

| Mineral | K_D at equilibrium | Source |
|---|---|---|
| Olivine | 0.30 +/- 0.03 | Roeder and Emslie (1970); Putirka (2008) |
| Orthopyroxene | 0.29 +/- 0.06 | Putirka (2008) |
| Clinopyroxene | 0.28 +/- 0.08 | Putirka (2008) |
| Garnet | 0.47 +/- 0.08 | Walter (1998); Grove et al. (2013) |

The Equilibrium K_D column reads within in green when K_D (Fe2+-Mg) falls inside the range, and below or above in yellow when it does not. Hover over the entry for the explanation. The CSV report and the Fe_restore sheet of the workbook carry the same check: both values, the reference K_D, its half-width, the verdict and the source.

The published values count only ferrous iron in the melt, while k uses total iron. Enter the Fe3+/total Fe of the melt in Fit settings, from the oxygen fugacity of the run or from a measurement, and Modalyx compares K_D = k / (1 - Fe3+/total Fe) with the range. The same value feeds the CIPW norm, so the two stay consistent. Ferric iron in the mineral is neglected: that is sound for olivine and makes the value a lower bound for pyroxene and spinel. If the ratio is unknown, leave it at zero: a value below the range can then still be an equilibrium pair in an oxidised melt, while a value above the range is not explained by ferric iron.

The garnet range covers two sets of peridotite melting experiments: 0.45 +/- 0.06 at 3 to 7 GPa (Walter, 1998) and 0.51 +/- 0.02 at 2.2 to 2.8 GPa (Grove et al., 2013). Both are for basaltic to komatiitic melts above 1380 C; garnet in cooler or silica-rich melts can lie outside it and still be in equilibrium.

For every plagioclase, a line under the table gives the Ca-Na exchange coefficient with the melt, K_D = (Ca/Na of plagioclase) / (Ca/Na of melt), in moles. It rises with the water dissolved in the melt: mostly below 2 in dry melts (rising with pressure, all below 2.5 up to 20 kbar), about 1.7 at 2 wt.%, 3.4 at 4 wt.% and 5.5 at 6 wt.% H2O (Sisson and Grove, 1993). Read it against the water content you expect; it is not marked as pass or fail.

With a melt and an olivine among the phases, the section Olivine-melt equilibrium (Rhodes diagram) plots the Mg number of each olivine against that of the melt, with the equilibrium curves of the olivine K_D range above. The melt's Mg number uses Fe2+ only, from the melt Fe3+/total Fe of Fit settings. Phase means are large points and their analyses small ones, all at the Mg number of the melt mean. An olivine below the curves is too rich in iron for the melt, as when the melt lost iron after the crystals grew; one above them is too magnesian for it, as in a relict core. An orthopyroxene or a clinopyroxene gets the same diagram of its own, with its own K_D range (Putirka, 2008). Hovering a point names the analysis and gives its Mg number. Each diagram can be saved as SVG or PNG.

A mismatch has three common causes: the mineral and the melt did not equilibrate, the mineral rim grew during the quench, or the melt lost iron after the crystals formed. The last one matters here: iron lost late from the melt lowers the Fe/Mg of the melt and raises k. Treat the check as one more piece of evidence about when the iron was lost, not as a verdict.

> The restoration is a sensitivity model, not a recovered equilibrium assemblage. Report it as conditional on the k values.

The restoration needs a melt among the active phases with FeOT and MgO above zero. A melt-free run needs an independent way to allocate the iron.

### Monte Carlo uncertainty

Calculate with Monte Carlo repeats the balance many times. Each time, every phase gets a fresh mean, made by resampling its analyses with replacement. A phase typed in by hand is varied by its standard deviation instead, entered on the Phases page under Standard deviations of typed phases (below the table), or pasted as a third column beside the composition; without one it is held fixed.

![Fe restoration and the olivine–melt equilibrium chart](img/09-restoration-monte-carlo.png)

The table gives the median, the 68 % interval and the 95 % interval of each mode, of the sum of yields and of the Fe deficit. One line above the table gives the verdict.

| Verdict | Meaning |
|---|---|
| Fe deficit (95 % interval above zero) | The loss is resolved. |
| Fe excess (95 % interval below zero) | An apparent gain is resolved. |
| Indistinguishable from zero | The interval spans zero. This does not demonstrate closure. |
| Most draws failed | The inputs do not support a balance; examine them before reporting. |

The intervals describe the uncertainty of the phase means. When uncertainties of the starting compositions or of the weighing are entered on the Charge page (section 8), every draw also gets its own starting bulk, and the intervals include those errors; otherwise the starting composition is held fixed, and a note says so. A phase with a single analysis is held fixed and is named in a note.

Few analyses make the intervals too narrow, not too wide. Resampling can only repeat the values that were measured, and two or three points rarely show the full scatter. In a test on synthetic data, the 95 % interval for the mean of one oxide held the true value as often as this:

| Analyses of the phase | Share of the 95 % intervals that hold the true mean |
|---|---|
| 2 | about 50 % |
| 3 | about 70 % |
| 4 | about 80 % |
| 6 | about 85 % |
| 10 | about 90 % |

A note under the table names every phase with fewer than five analyses. Measure more points on such a phase, or report its intervals as a lower limit.

The calculation needs something to vary: a phase with two or more analyses or an entered standard deviation, or an uncertainty of the starting composition.

Two charts under the table show the draws themselves.

![The Monte Carlo table and its two charts](img/19-monte-carlo-charts.png)

- The histogram on the left is the Fe deficit of every draw. The three vertical lines are the 2.5 %, 50 % and 97.5 % points, the same numbers as in the table. A histogram that stays clear of zero is a resolved deficit.
- The scatter on the right plots the mode of one phase against the mode of another, one dot per draw. Choose the two phases above the chart. A round cloud means the two modes are determined independently. A narrow diagonal band means the balance trades one phase for the other: their sum is known better than either one. Report such a pair with that caveat.

Save SVG and Save PNG (600 dpi) write the two charts as one figure. Save chart data writes every draw as a CSV table: the Fe deficit and the mode of each phase, one row per draw.

### Uncertainty of the means, or heterogeneity

The Monte Carlo calculation can answer two different questions. Choose with Monte Carlo draws single analyses in Fit settings.

| Setting | Each draw uses | The intervals describe |
|---|---|---|
| Off (the default) | For every phase, a fresh mean of its analyses, resampled with replacement | How well the phase means are known. More analyses make the intervals narrower. |
| On | For every phase, one of its analyses | What the result would be if any single analysis stood for the phase: the effect of zoning and of mixed populations. More analyses do not make these intervals narrower. |

![The same run with single-analysis draws: wider intervals](img/18-heterogeneity.png)

Report the default intervals as the uncertainty of the result. Use the second setting as a test. If the intervals grow many times wider, or the histogram shows two humps, the analyses of some phase are not one population: look at the chart on the Analyses page, and split the phase with Population or exclude the stray analyses. The note under the table always states which of the two was calculated.

### CIPW norm of the melt

![CIPW norm of the melt](img/10-cipw.png)

For every melt among the phases, CIPW norm opens the normative minerals in wt.%, the anorthite content of plagioclase in mol%, the Mg number of the silicates and the differentiation index. The norm is volatile-free and normalised to 100 %. The Excel file also holds the volume norm and the density.

## 10. Layered and sandwich charges

The pictures in this section use the synthetic sandwich project crates/mb-core/tests/examples/sandwich_example.json in the repository: 30 % A and 70 % B by mass, with 25 % of the iron missing.

![A sandwich charge whose layer masses were not weighed](img/11-sandwich-charge.png)

When the layer masses were weighed, the whole-charge bulk is the mass-weighted sum of the starting materials, and the balance runs exactly as for a single charge.

When they were not weighed, Modalyx solves the mass fraction of each starting material together with the phase yields. The result section Load fractions solved from chemistry gives the best fit and the feasible range: every set of fractions whose misfit stays within the Load-fraction tolerance of the best one.

![Load fractions solved from the chemistry](img/12-sandwich-result.png)

Read the range, not only the best value. A narrow range means the chemistry fixes the proportions. A wide range means the starting materials are too alike, or the phases too few, to tell.

For an A | B | A sandwich only the total mass of A enters the balance. Chemistry cannot divide it between the two outer layers.

Load fractions are solved on one basis. The fit on the other basis then reads Not available; enter weighed loads to compare wet and dry.

A whole-charge balance assumes the charge reacted as one system. If the layers did not equilibrate, use the Domain / status row on the Phases page to record which phases belong to which layer, and treat the whole-charge modes as an average.

## 11. Volatile-bearing and volatile-free samples

Wet_MB treats the H2O and CO2 you entered as measured quantities. Use it when the volatile contents of the starting material and of the phases are known, for example from a measured loss on ignition and from analysed glasses.

Use the dry basis when dissolved volatiles were not measured, or when a free fluid may have left the charge. Dry_MB scales the twelve dry oxides to 100 before fitting, which removes the unknown volatile content from the problem. Leave H2O and CO2 at zero in the phases in that case.

A fluid that stayed in the charge can be entered as its own phase on the Phases page.

Low totals of hydrous minerals, carbonates and glasses are expected and are never a reason for rejection. Record the reason for any exclusion in Reason / note.

### The volatile budget of the melt

When the starting composition holds H2O or CO2 and a melt is marked, the Mass balance page adds a section Melt volatile budget with two numbers.

| Number | Meaning |
|---|---|
| Volatiles if the melt holds them all | The H2O + CO2 of the charge divided by the mass of melt plus those volatiles, in wt.%. An upper bound when hydrous minerals, carbonate or a fluid are present. |
| By difference | 100 minus the analysed total of the melt. It also holds unanalysed elements, the oxygen of ferric iron and beam effects. |

The two should roughly agree in a closed capsule. A by-difference value well below the first number points to volatile loss or a separate fluid; a value well above it points to something other than volatiles in the gap. The same two numbers are written to the report.

## 12. Saving and exporting

| Action | File | Content |
|---|---|---|
| Save, Save as | A .modalyx file of your choice | The whole project. Open it later with Open project or Open recent, or with a double-click when Modalyx was installed with the installer. |
| Save report (CSV) | mass_balance_report.csv, with the Run ID in front | Inputs, every fit, residuals, restoration, Monte Carlo and CIPW as one table. |
| Save workbook (Excel) | mass_balance.xlsx, with the Run ID in front | The same on separate sheets, with tables ready for a manuscript in front, plus the raw data and the image evidence. |
| Save SVG | A .svg file | The chart above the button as a vector drawing on white. |
| Save PNG (600 dpi) | A .png file | The same drawing as a picture at 600 dots per inch. The text is set in Liberation Sans, a free font that comes with Modalyx, so the picture is the same on Windows, macOS, Linux and in the web version. |
| Save chart data | A .csv file | The numbers behind the chart. |
| Save annotated SVG or PNG on Images | A .svg or .png file | The BSE image with points, scale bar, distances and legend (section 6). |
| Copy table, Copy summary | The clipboard | Phase compositions (Phases page) or the mass-balance summary (Mass balance page) as a Markdown, LaTeX or tab-separated (Excel, Word) table. |
| Save table (CSV) on Run series | run_series.csv | The run series table. |
| Save workbook (Excel) on Run series | run_series.xlsx | Three sheets: the run series table, every phase of every run with its mode and composition, and the Thermobar columns. |
| Save for Thermobar (CSV) on Phases or Run series | thermobar.csv, run_series_thermobar.csv | Melt and mineral compositions with Thermobar's column names, one row per run. |
| Save series on Run series | runs.modalyx-series | The whole series: a copy of every project in the table. |

Chart figures are drawn from the plotted numbers, not copied from the screen. They look the same whatever the window size, the theme or the scroll position, with dark text on a white background. The SVG can be edited in a drawing program and placed in a manuscript at any size.

A figure is 90 mm wide, one column of most journals, and a pair of charts 180 mm. The axes are ticked inwards on all four sides, the legend stands above the frame, and charts side by side are lettered (a) and (b). The colours are those of Okabe and Ito, which stay apart for readers with colour-vision deficiency, and each phase also has its own symbol. There is no title in the figure: that belongs in the caption. An error bar longer than the axis is cut at the frame and has no cap there.

Copy summary gives the yields and modes of the fit that feeds restoration, the sum of yields, the RMSE and the Fe deficit; after a Monte Carlo calculation the modes and the deficit carry their 68 % intervals.

Copy methods paragraph, beside it, writes a paragraph for the Methods section from what the project used: the version of Modalyx with the DOI that covers all versions (replace it by the DOI of your version, given on the website, when the journal asks for it), the phases with the number of analyses behind each mean and how many were excluded, the fit, the oxides it fitted and their basis, any row scales, the sum of yields, RMSE and Fe deficit, the 95 % interval of the deficit, the draws, the seed and what varied in them when Monte Carlo ran, and the melt Fe3+/total Fe. Minor oxides fitted on rows of their own (NiO, for example) are named with the fitted oxides, and a layered or sandwich charge is described with its starting materials, with the fitted mass fractions when the loads were not known. It is a starting point: check it and edit it to the journal's style.

The two save buttons on the Mass balance page appear after a calculation.

A project file is plain text in the JSON format. Files with the ending .json, as written by earlier versions and by the examples in the repository, open in the same way, and a project may be saved under either ending.

Save writes to the file the project was opened from or last saved to. Save as asks for a new name. Open recent in the sidebar lists the last eight files; the list is kept between sessions on this computer.

| Sheet of the workbook | Content |
|---|---|
| Tables | Two tables ready for a manuscript: the phase compositions (mean and 1 SD, total, Mg#, mineral name, number of analyses) and the mass balance (yields, modes with their 68 % intervals, RMSE and Fe deficit). |
| Raw data | Every imported analysis with its name, mineral, formula check, beam diameter, tick, reason and position. |
| Final | Mean, standard deviation, minimum and maximum of each phase, with the minor analytes below. |
| Standards | Recovery and first-to-last change of each secondary standard; only when analyses are named Standard. |
| Mineral formulae | Cations per formula unit, end-members, and Fe3+/total Fe from stoichiometry for pyroxenes, garnets and spinels. |
| Images | For each point and image: acquisition link, position in pixels, your verdict and reason. |
| Inputs | Run description, charge and starting compositions. |
| Wet_MB, Dry_MB, Selected_raw, Selected_norm, Closed_Fe | One sheet per fit. |
| Fe_restore | The restoration, with the equilibrium K_D check of each mineral. |
| Monte_Carlo | The intervals. |
| Audit | The fit that feeds restoration with live formulas (see below). |
| CIPW | Weight norm, volume norm and density of each melt. |
| Manifest | What each sheet holds, with the software version, settings and seed, so the result can be reproduced. |

Numbers are shown with a fixed number of decimals per column and keep their full value in the cell. Sheets are set up to print in landscape on A4. When a workbook of Modalyx is opened as a table, only its Raw data sheet is read: the means on the other sheets are not analyses.

The Audit sheet holds the yields, the phase compositions and the starting bulk of the fit that feeds restoration as plain numbers, and calculates from them with Excel formulas: the calculated bulk of each oxide (SUMPRODUCT of the yields and the phase row), its residual, the totals, the sum of yields and the three forms of the Fe deficit. A reviewer can follow every number, and changing a yield or a composition in Excel updates the rest. The other sheets hold values only.

In the web version the files are downloaded by the browser.

## 13. Run series

A set of experiments is easier to read side by side. The Run series page puts the results of several saved projects into one table and one chart.

![Four runs compared, with the Fe deficit plotted against temperature](img/21-run-series.png)

Save each run as its own project first. Then press Add project files and choose them all, or drop the files on this page. Add the open project adds the project you are working on, as it is now. The picture here uses four copies of the demo session, saved as projects with different temperatures and iron contents.

Each row is one run. The run details (pressure, temperature, duration) come from its Charge page, and the name is its Run ID, or the file name when the Run ID is empty.

| Column | Meaning |
|---|---|
| Fit, Status | The fit that the project uses for restoration and Monte Carlo (Fit settings), and whether it solved; Check marks a fit that the Mass balance page would mark Check too, with the reason when the pointer rests on it. Each run is read on its own chosen fit. |
| Fe deficit (%), Fe deficit (g Fe / 100 g) | The apparent Fe deficit of that fit. |
| Sum of yields, RMSE | Recovery and quality of that fit. |
| Restored melt FeOT/MgO | From the Fe restoration, when it could be calculated. |
| One column per phase (wt.%) | The retained mode. Phases are matched by name, so give the same phase the same name in every project. |

Sort by run name orders the rows, and remove takes one out. Bring back returns the run removed last, all runs after Clear, or the runs shown before a saved series was opened. The link open loads that run's project in the workspace in place of the open one (you are asked first if it has unsaved changes; a run from a saved series comes without its analyses and images, and Save then asks for a file name). Save table (CSV) writes the table, and Save workbook (Excel) writes it with two more sheets: every phase of every run with its mode and composition, and the Thermobar columns. The columns end with the melt of each run, its oxides and Mg#, so the chart below can follow the liquid line of descent against temperature or pressure.

Save for Thermobar (CSV) writes one row per run for the Python package Thermobar (Wieser et al., 2022): the run, P in kbar and T in K from the run details, the melt as _Liq columns with Fe3Fet_Liq, and the first phase of each mineral Thermobar knows as _Ol, _Opx, _Cpx, _Gt, _Plag, _Kspar, _Amp and _Sp columns, with FeOt for total Fe. Read it with Thermobar's import_excel to pair the phases for thermometry and barometry. The Phases page has the same button for the open project.

Under the table, the chart plots any column against the order in the table, against temperature, pressure or duration, or against the melt's MgO or the melt fraction of the fit. For the run details, Modalyx takes the first number in their text and brings it to one unit. A melt oxide against melt MgO is a Harker diagram of the liquid line of descent; against the melt fraction, how the melt changes as it is consumed. Tick reverse X to draw the axis from high to low, so that cooling and differentiation run from left to right; the stacked modes and the saved figures follow.

| Axis | Unit | Also understood |
|---|---|---|
| Temperature | degrees C | K |
| Pressure | GPa | kbar, MPa, kPa, bar, mbar, atm |
| Duration | hours | min, s, d, weeks |

So 1523 K is plotted at 1249.85, 15 kbar at 1.5 and 90 min at 1.5. The first number counts and the first word after it is the unit: 15 ± 0.5 kbar is 1.5. 1e-4 GPa and 1 250 °C are read as well, and 2 h 30 min is 2.5 h; a power written out, such as 10^-4 GPa, is not read. A number without a unit is taken as already in the unit of the axis. Runs without a number there are left out, and a line says how many. The CSV table carries the converted values beside the text.

Runs with both a temperature and a pressure are also placed on a P-T diagram, Phase assemblages in P-T: each run at its temperature and pressure, labelled with the phases of its fit (modes above 0.5 wt.%, minerals abbreviated as Ol, Opx, Cpx, Grt, Pl and so on after Whitney and Evans, 2010), with a marker that grows with the mode of the melt. Runs at the same temperature and pressure, such as a time series or a reversal, share one marker, and their labels are joined. Among many runs the whole labels would lie over each other: the diagram then writes only the names of the runs, and the saved figure does so from seven markers on. Hovering a marker gives its runs, temperature, pressure and melt mode. It can be saved as SVG or PNG like the other charts.

Phase modes, stacked shows the modes of each run as bands that add up to 100 wt.%, against the quantity chosen for the chart above (temperature, pressure, duration or the order of the table). The melt is the bottom band, so the melt fraction reads straight off the axis. Read across it to see where a phase comes in or goes out and which phases a rising melt fraction consumes. Hovering a band gives that phase's own mode. Runs without that value or without a solved fit are left out; when two runs share the same value, a note says so, as the bands then step at that value. It can be saved as SVG or PNG.

Every project is calculated as it was saved, with its own Monte Carlo settings. Where a run has something to propagate (analyses behind its phase means, or entered uncertainties), the chart draws error bars on the Fe deficit, the sum of yields and the modes: thick for the 68 % interval, thin for the 95 % interval. Hover over a value in the table to read the intervals.

The series belongs to the session and is not stored in a project file. Save series writes it to a file of its own (.modalyx-series) that holds a copy of every project; open that file by double-click (Windows application, once installed), with Add project files, or drop it on the window, to get the table back.

## 14. Command line

The desktop program also works without its window.

| Command | Result |
|---|---|
| modalyx | Opens the window. |
| modalyx folder | Opens the window with the session folder imported. |
| modalyx folder --images | The same, starting on the Images page. |
| modalyx table.csv | Opens a table (CSV, Excel) in the column check, as Open table does. A file dropped on the program's icon opens the same way. |
| modalyx project.json | Opens the project with its results calculated. |
| modalyx-cli run project.json | Prints the full report as CSV. |
| modalyx-cli run project.json --mc | The same with the Monte Carlo calculation. |
| modalyx-cli run project.json --xlsx out.xlsx | Also writes the Excel workbook. |
| modalyx-cli import folder | The folder may also be a table (CSV, Excel). Lists every analysis with its suggested phase, mineral name, formula check, beam diameter, total rule and Mg number. |
| modalyx-cli import folder --xlsx out.xlsx | Accepts every first suggestion, builds the means and writes the workbook. |
| modalyx-cli series run1.json run2.json ... [--xlsx out.xlsx] | Prints the Run series table as CSV, as Save table (CSV) on the Run series page writes it. Saved series (.modalyx-series) can be given too. --xlsx also writes the workbook of Save workbook (Excel). |
| modalyx-cli --help | Lists these commands. |
| modalyx-cli --version | Prints the version. |

A mistake, such as a file that does not exist or is not a project, prints one line starting with modalyx: and ends with exit code 1, so a script can stop there. `modalyx-cli` is installed beside `modalyx` and takes the same commands. Use it for the commands that print: a shell waits for it, and its output can be redirected to a file (`modalyx-cli run project.modalyx > report.csv`) or piped. `modalyx` itself is a windowed program, and PowerShell neither waits for it nor captures its output.

Where the two programs are, when a shell answers that it does not know modalyx-cli:

| System | Place |
|---|---|
| Windows | The installer puts both in %LOCALAPPDATA%\Modalyx, which is not on the search path. In PowerShell type the full path: & "$env:LOCALAPPDATA\Modalyx\modalyx-cli.exe" run project.json. To type only modalyx-cli, add that folder to the Path variable of your account (Settings, search for environment variables), then open a new terminal. |
| macOS | /Applications/Modalyx.app/Contents/MacOS/modalyx-cli |
| Linux | The package puts modalyx and modalyx-cli on the search path. From the .tar.gz, type the path of the unpacked file. |

The last command is a quick first look at a session. It accepts suggestions without review, so do not report its phase means.

## 15. Reading the result

Before reporting a number, go through these checks.

- Which fit to report? The one chosen under Fit settings as the fit used for restoration and Monte Carlo: its numbers are in the tiles at the top and in Copy summary, and its column heading in the comparison table is highlighted. Choose it before looking at the numbers: Wet_MB when H2O and CO2 are measured or every phase totals close to 100 wt.%, Dry_MB when the volatile content of the melt is unknown or its total is low, a selected fit when some oxides are unreliable (for example Na2O lost under the beam). The other fits are checks.
- Do the fits agree? Wet_MB, Dry_MB and the two selected fits should give similar modes and a similar Fe deficit. A fit that disagrees usually points at one poorly measured or poorly chosen oxide.
- Is the misfit small? An RMSE of a few tenths of a wt.% is typical of good data. A larger value means a phase is missing or a composition is wrong; open Oxide residuals to see which oxide carries it.
- Is the sum of yields close to one? A sum well below one, beyond what the lost iron explains, means missing mass: an unanalysed phase, lost melt or volatiles.
- Are the phases resolved? A Gram determinant near zero or the status Phases not resolved means the balance cannot separate two phases.
- Do the proportions depend on the scales? Repeat the fit with each scale at about 1 % of the starting composition (Fit settings). If the modes move by more than their Monte Carlo interval, report the range.
- Is the deficit resolved? Run the Monte Carlo calculation and read the verdict. Its 95 % interval then stands under the Fe deficit tile. It carries the scatter of the analyses and the entered uncertainties of the starting composition and the weighing, not systematic errors such as calibration, a misnamed or mixed analysis or an unanalysed phase, so the true value can lie outside it. On the demo session the interval is about 19.2 to 19.8 % while the true value is 20 %: these 23 invented analyses happen to be an unlucky set. When the same session is invented 1000 times, the 95 % interval holds the true value in 92 % of the cases, a little less than 95 % because a mean of six to ten analyses gives only a rough idea of the scatter. With few analyses per phase, read the interval as a minimum.
- Are the phases homogeneous? Look for entries in the Outlier / formula column, and compare the Monte Carlo intervals with and without single-analysis draws.
- Do the minerals and the melt agree? The Equilibrium K_D column should read within for olivine and pyroxenes that grew from the melt you analysed.

An apparent Fe deficit is the iron not found in the analysed phases. It is evidence of loss to the capsule only together with independent evidence, such as a capsule assay or an iron-bearing alloy rim. Unanalysed iron-rich phases (sulfide, metal, oxide) also produce an apparent deficit.

A negative deficit, an apparent gain, most often means the starting composition has less iron than was actually loaded, or that an iron-poor phase is over-represented in the means.

## 16. Troubleshooting

| What you see | Likely cause and what to do |
|---|---|
| The folder imports no analyses | The folder holds no elem.qnt and wt.qnt files. Choose the session folder, or a folder above it. |
| A table imports no analyses | Neither a header row nor the first column names the oxides (SiO2 among them), or every analysis has fewer than three oxide values. |
| A cell is marked "no number" | The table holds text in an oxide cell, which counts as 0. Correct the table and open it again: the analysis is replaced, and its name and note stay. Or exclude the analysis. |
| No images are found | The pictures have no JEOL text file of the same name beside them, or that file has no stage position. |
| Points are mirrored on the image | The instrument maps stage axes the other way. Use mirror X or mirror Y and compare landmarks. |
| Points are named by the position file but fall outside the field | The stage was recalibrated between the image and the analyses, or the link refers to another image. Do not rely on that image. |
| The photo of an image is missing | The project keeps the place of each photo, not the photo. It is missing when the session folder was moved, or when the browser version restored the project of the last visit. Import the session folder again: analyses already present are skipped, and names, notes and decisions stay. |
| Many yellow or grey points on one image | With linked points only unticked, every analysis whose stage position falls in the field is shown, and other samples were analysed at the same stage coordinates. Tick linked points only, press remove stray points, or remove single points with the Delete key. |
| Glass is suggested as amphibole | The two overlap chemically. Check the texture and use Name ambiguous as glass. |
| An analysis is red in Total rule | A nominally anhydrous mineral with a total outside 98.5 to 101.5 wt.%. Leave it out, or tick it and write the reason. |
| Enter the starting composition | The Charge page has no composition for a starting material. |
| Nothing to fit yet | No phase is active: build the phase means on the Analyses page or enter compositions on the Phases page, or tick In the balance for at least one phase. The card names what is missing and opens the page for it. |
| A starting material: the composition adds up to ... wt.% | A weighed starting composition is far above 100 wt.% (a mass or a misplaced decimal point), or empty while its mass is entered. Correct it on the Charge page. |
| No feasible non-negative solution | No mixture of the phases with positive amounts matches the starting composition. Check the phase names and the starting composition. |
| Too few oxides | Fewer fitted oxides than phases. Tick more oxides in Fit settings. |
| Phases not resolved | Two phases are too alike in the fitted oxides. Add oxides that separate them, or combine the phases. |
| Restoration is not run | No melt is selected, or the melt has no FeOT or MgO. Select the melt on the Phases page. |
| Monte Carlo has nothing to propagate | Every phase has a single analysis. Include more analyses. |
| Results look out of date | A line at the top says the inputs changed, and the reports and tables cannot be saved or copied until the results are current. Press Calculate again, or tick Recalculate when the inputs change in Fit settings. |
| Something was changed or cleared by mistake | Press Undo at the foot of the sidebar, or Ctrl+Z after clicking outside any text box. |
| The table shows fewer rows than were imported | A filter is active. Empty the filter box and set the list beside it to All analyses. |
| Many analyses of one phase are flagged as outliers | The phase holds two populations, for example cores and rims. Give them Population labels; each population is then tested on its own. |
| The BSE image is flat and grey | Press auto on the Images page. |
| Equilibrium K_D reads above or below | See The equilibrium check in section 9. Check the phase names, and whether rims or quench crystals entered the mean. |
| Windows warns when the installer starts | The installer is not signed. Choose More info, then Run anyway. |
| macOS does not open Modalyx the first time | The application is not signed with a developer certificate. Open System Settings, Privacy & Security, and choose Open Anyway. |

## 17. Methods and sources

| Quantity | Definition |
|---|---|
| Yield | y, grams of a phase per gram loaded. Not forced to sum to one. |
| Retained mode | The yield of a phase divided by the sum of the yields. |
| Fit | Minimises the sum over fitted oxides of ((calculated - loaded) / scale) squared, with every yield zero or positive. |
| RMSE | Square root of the sum over fitted oxides of (calculated - loaded) squared, divided by the number of fitted oxides that are not zero in the starting material and in every phase. |
| Fe deficit | D = FeOT loaded − sum of (yield × FeOT). Percent = 100 D / FeOT loaded. Elemental Fe = D × 55.845 / 71.844. |
| Total iron | FeOT = FeO + 0.89981 × Fe2O3. |
| Fe restoration | k = (FeOT/MgO) phase / (FeOT/MgO) melt. Restored FeOT of a phase = k x z x MgO, with z, the melt FeOT/MgO, solved so that the phases hold the loaded iron. |
| Formula check | Cations from the oxide ratios, so that the total has no influence, compared with the sites of the mineral; Fe3+ taken from the cation sum where the mineral holds it. |
| Photo check | Spearman rank correlation between the grey level under each mineral point and its mean atomic number by mass. |
| Total rule | 98.5 to 101.5 wt.% inclusive, nominally anhydrous minerals only. |
| Outlier flag | Modified z-score 0.6745 x (value - median) / MAD above 3.5 in any oxide with a median of at least 0.5 wt.%, within one phase and population of five or more analyses. |
| Monte Carlo | Default: each draw resamples the analyses of a phase with replacement and averages them. Single-analysis draws: each draw takes one analysis per phase. With entered uncertainties, each draw also varies the starting compositions and the weighed masses. Intervals are percentiles of the draws. |
| Equilibrium check | K_D(Fe2+-Mg) = k / (1 - melt Fe3+/total Fe), compared with 0.30 +/- 0.03 for olivine, 0.29 +/- 0.06 for orthopyroxene and 0.28 +/- 0.08 for clinopyroxene. |
| Plagioclase-melt exchange | K_D(Ca-Na) = (Ca/Na) plagioclase / (Ca/Na) melt, in moles. |
| Fe3+ from stoichiometry | Fe3+ = 2X (1 - T/S) per X oxygens, with T the ideal and S the found number of cations (all Fe as FeO). |
| Melt volatile budget | 100 V / (M + V), with V the H2O + CO2 of the charge and M the volatile-free mass of melt, compared with 100 minus the analysed total of the melt. |
| CIPW norm | Standard norm calculation (steps after Johannsen, 1931, as set out by K. Hollocher), volatile-free. |

### Checked against published experiments

Prissel, Olive and Krawczynski (2023) publish the analyses of four experiments together with the phase proportions found by their program LIME, which fits logarithms of ratios and takes each oxide with its own uncertainty. Here are the same analyses in Modalyx: Wet_MB with the preset scales of 1.00, and Wet_MB with every scale at 1 % of the starting composition (at least 0.01). All values are wt.% of the retained phases.

| Experiment | LIME, mean and 1 s.d. | Modalyx, scales 1.00 | Modalyx, scales 1 % of the starting composition |
|---|---|---|---|
| C321 | glass 91 ± 1, orthopyroxene 5 ± 2, olivine 4 ± 1 | 92.8, 2.7, 4.5 | 91.7, 5.1, 3.1 |
| C309 | glass 73 ± 3, orthopyroxene 20 ± 2, clinopyroxene 5 ± 4, ilmenite 2 ± 1, spinel 0.8 ± 0.2 | 77.5, 20.1, 2.2, 0, 0.2 | 76.6, 19.6, 2.5, 0.4, 1.0 |
| STV315 4-6 | glass 37 ± 16, plagioclase 22 ± 7, clinopyroxene 21 ± 8, orthopyroxene 12 ± 10, olivine 8 ± 5 | 57.9, 14.2, 21.6, 0, 6.3 | 59.0, 17.9, 14.7, 0, 8.4 |
| L007 | glass 42 ± 6, amphibole 25 ± 4, orthopyroxene 16 ± 2, clinopyroxene 10 ± 4, plagioclase 7 ± 6 | 41.7, 46.5, 4.8, 2.1, 4.9 | 60.0, 22.0, 8.5, 9.5, 0 |

With scales of 1.00 the two programs agree within two standard deviations on C321, where the phases are few and differ clearly, and on C309 except for the spinel. They also do on STV315 4-6, but only because LIME's own uncertainties are wide there. They do not on L007: amphibole, the pyroxenes, plagioclase and melt can stand in for one another, so the proportions depend on how the oxides are weighted. The Fe deficit depends on it much less: -2.6 and -1.7 % for C321, 8.5 and 8.9 % for C309, 3.3 and 1.8 % for STV315 4-6, 35.9 and 37.5 % for L007 (first with scales of 1.00, then of 1 %). For such charges repeat the fit with other scales and report the range; the Monte Carlo interval does not include it. Modalyx adds a note when the two weightings differ by more than 5 wt.% in any phase: here for STV315 4-6 (6.9) and L007 (24.5), not for C321 (2.4) or C309 (0.9). The limit rests on these four experiments.

### Checked against MassBalanceCal

MassBalanceCal (Zhang, 2025) is an independent Python program that solves the same non-negative least squares on compositions normalised to 100. Its tutorial holds nine experimental runs on one starting composition (1160 to 1320 °C, QFM) with glass, olivine, spinel and clinopyroxene, and its single-run result. It fits FeO and adds pure FeO and pure Na2O as phases for iron and sodium loss. With the same phases and FeO fitted (Closed_Fe), Modalyx gives the same proportions within 0.004 in every run; the difference comes from the closure that Closed_Fe imposes (the MassBalanceCal yields sum to 0.994 to 1.003). Leaving FeO and the pure FeO phase out, as Modalyx does for the Fe deficit (Dry_MB), the proportions stay within 0.015. MassBalanceCal finds iron loss in one run only, 0.05 g FeO per 100 g in 17As1, where the Modalyx Fe deficit is 0.047 g. In the other runs its pure FeO is zero and the Modalyx deficit is slightly negative (-0.1 to -0.8 g): a phase cannot be negative, the deficit can. The test massbalancecal.rs repeats this comparison with every build.

### References

- Albarède, F. and Provost, A. (1977). Petrological and geochemical mass-balance equations: an algorithm for least-square fitting and general error analysis. Computers & Geosciences 3, 309-326. https://doi.org/10.1016/0098-3004(77)90007-3
- Bryan, W. B., Finger, L. W. and Chayes, F. (1969). Estimating proportions in petrographic mixing equations by least-squares approximation. Science 163, 926-927. https://doi.org/10.1126/science.163.3870.926
- Prissel, K., Olive, J.-A. and Krawczynski, M. J. (2023). A log-ratio-based algorithm for petrologic mass-balance problems and uncertainty assessment. Geochemistry, Geophysics, Geosystems 24, e2023GC011234. https://doi.org/10.1029/2023GC011234 (its Appendix E5: iron loss from a fit without iron)
- Ratajeski, K. and Sisson, T. W. (1999). Loss of iron to gold capsules in rock-melting experiments. American Mineralogist 84, 1521-1527. https://doi.org/10.2138/am-1999-1005
- Roeder, P. L. and Emslie, R. F. (1970). Olivine-liquid equilibrium. Contributions to Mineralogy and Petrology 29, 275-289. https://doi.org/10.1007/bf00371276
- Putirka, K. D. (2008). Thermometers and barometers for volcanic systems. Reviews in Mineralogy and Geochemistry 69, 61-120. https://doi.org/10.2138/rmg.2008.69.3
- Walter, M. J. (1998). Melting of garnet peridotite and the origin of komatiite and depleted lithosphere. Journal of Petrology 39, 29-60. https://doi.org/10.1093/petroj/39.1.29
- Grove, T. L., Holbig, E. S., Barr, J. A., Till, C. B. and Krawczynski, M. J. (2013). Melts of garnet lherzolite: experiments, models and comparison to melts of pyroxenite and carbonated lherzolite. Contributions to Mineralogy and Petrology 166, 887-910. https://doi.org/10.1007/s00410-013-0899-9
- Sisson, T. W. and Grove, T. L. (1993). Experimental investigations of the role of H2O in calc-alkaline differentiation and subduction zone magmatism. Contributions to Mineralogy and Petrology 113, 143-166. https://doi.org/10.1007/bf00283225
- Zhang, Y. (2025). MassBalanceCal: mass balance calculation for petrology. https://github.com/eazzzon/MassBalanceCal (tutorial input and single-run benchmark, as of January 2025).
- Droop, G. T. R. (1987). A general equation for estimating Fe3+ concentrations in ferromagnesian silicates and oxides from microprobe analyses, using stoichiometric criteria. Mineralogical Magazine 51, 431-435. https://doi.org/10.1180/minmag.1987.051.361.10
- Iglewicz, B. and Hoaglin, D. C. (1993). How to Detect and Handle Outliers. ASQC Quality Press, Milwaukee (the modified z-score).
- Whitney, D. L. and Evans, B. W. (2010). Abbreviations for names of rock-forming minerals. American Mineralogist 95, 185-187. https://doi.org/10.2138/am.2010.3371
- Le Bas, M. J., Le Maitre, R. W., Streckeisen, A. and Zanettin, B. (1986). A chemical classification of volcanic rocks based on the total alkali-silica diagram. Journal of Petrology 27, 745-750. https://doi.org/10.1093/petrology/27.3.745
- Le Bas, M. J., Le Maitre, R. W. and Woolley, A. R. (1992). The construction of the total alkali-silica chemical classification of volcanic rocks. Mineralogy and Petrology 46, 1-22. https://doi.org/10.1007/bf01160698
- Morimoto, N. (1988). Nomenclature of pyroxenes. Mineralogy and Petrology 39, 55-76. https://doi.org/10.1007/bf01226262
- Deer, W. A., Howie, R. A. and Zussman, J. (1992). An Introduction to the Rock-Forming Minerals, 2nd edition. Longman, Harlow (feldspar names).
- Wieser, P. E. et al. (2022). Thermobar: an open-source Python3 tool for thermobarometry and hygrometry. Volcanica 5, 349-384. https://doi.org/10.30909/vol.05.02.349384 (the column names of Save for Thermobar)
- Hirschmann, M. M. et al. (2008). Library of Experimental Phase Relations (LEPR): a database and web portal for experimental magmatic phase equilibria data. Geochemistry, Geophysics, Geosystems 9(3). https://doi.org/10.1029/2007GC001894 (with PetDB, the analyses on which the suggestions were tested)

Phase suggestions use the mineral reference of RockMin ID (rockminid.github.io). When you use the suggestions, cite its paper: Tiwari and Ghosh (2026), SoftwareX 36, 103264, https://doi.org/10.1016/j.softx.2026.103264.

## 18. Glossary

| Term | Meaning |
|---|---|
| Analysis, spot, point | One microprobe measurement at one position. |
| BSE image | Back-scattered electron image; brightness follows the mean atomic number. |
| Bulk | The composition of everything that was loaded. |
| Charge | The material inside the capsule. |
| Dry basis | Compositions without H2O and CO2, scaled to 100. |
| FeOT | Total iron expressed as FeO. |
| Fe deficit | Iron loaded minus the iron in the phases, in % of the iron loaded. |
| Interval (68 %, 95 %) | The range that holds this share of the Monte Carlo results. |
| K_D | Exchange coefficient: the Fe/Mg ratio of a mineral divided by that of the melt. |
| MAD | Median absolute deviation, a measure of spread that single stray values do not inflate. |
| Mode | The proportion of a phase, in wt.%. |
| Monte Carlo | The balance repeated many times with inputs varied within their errors, to see how far the result moves. |
| Outlier | An analysis that stands apart from the others of its phase. |
| Population | A named group of analyses within one phase. |
| Residual | Calculated minus loaded value of an oxide. |
| RMSE | Root mean square error: the typical misfit of the fitted oxides, in wt.%. Up to a few tenths is usual; section 15 says how to judge it. |
| Session | All analyses and images acquired in one sitting at the instrument. |
| Wet basis | Compositions as entered, with H2O and CO2. |
| Yield | The mass of a phase per unit mass loaded. |
