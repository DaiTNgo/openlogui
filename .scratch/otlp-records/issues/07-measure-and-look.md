# 07: Measure, and look at it in the app

**What to build:** proof that it is right and still fast, on files like the user's.

**Blocked by:** 01 to 06.

**Status:** ready-for-human

- [ ] An ordinary log of the usual size opens as fast as before, within the noise of three runs
- [ ] An OTLP file of the same number of records, once one a line and once 1,000 a line: opening, memory, Search and scrolling are close to each other
- [ ] A Search for a service that has every record of the file: time, and the counts and the Overview Ruler with that many Matches
- [ ] One line of 10,000 records: scrolling and the Inspector stay smooth
- [ ] In the app, light and dark: Main View, Patterns, Inspector, a Bookmark, the OpenTelemetry tab
- [ ] The user's own OTLP file. It has not been tried yet with any of the OTLP work
