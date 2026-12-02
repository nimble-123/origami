// The code the website shows, in one place. The sample class itself is
// site/samples/zcl_flight_check.clas.abap (with its origami.toml); these are
// the pieces of it that the page shows on their own. Formatted output is
// never written here: the page and site/fill.mjs ask origami for it.

/** line_width in site/samples/origami.toml. */
export const SAMPLE_WIDTH = 72;

/** The call the check follows token by token. */
export const CHECK_SOURCE =
  "DATA(ls_rule) = zcl_flight_rules=>get( iv_carrier = is_flight-carrid iv_date = sy-datum iv_mode = 'A' ).";

/** The playground's examples for Fix mode: short programs in which several
 * rules apply. `rules` are the rules an example turns on (rules/ids of
 * docs/REWRITES.md); `label` is its name in the example picker. Written for
 * this page; the output is never written here, origami fix makes it. */
export const FIX_EXAMPLES = {
  "fix-obsolete": {
    label: "Obsolete statements",
    lang: "abap",
    rules: ["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003", "ABAP-FIX-004", "ABAP-FIX-005", "ABAP-FIX-008", "ABAP-FIX-012", "ABAP-FIX-014", "ABAP-FIX-022"],
    text: `REPORT zflight_report.

START-OF-SELECTION.
  PERFORM show_flights.

FORM show_flights.
  DATA: lv_count TYPE i.
  DATA: lt_flights TYPE STANDARD TABLE OF sflight.
  DATA lv_seats TYPE i.

  SELECT * FROM sflight INTO TABLE lt_flights.
  DESCRIBE TABLE lt_flights LINES lv_count.
  MOVE lv_count TO lv_seats.
  ADD 10 TO lv_seats.
  IF NOT lv_count IS INITIAL AND lv_seats GE 20.
    CALL METHOD cl_demo_output=>display EXPORTING data = lt_flights.
  ENDIF.
  IF lv_count EQ 0.
    WRITE 'no flights'..
  ENDIF.
ENDFORM.
`,
  },
  "fix-loop": {
    label: "CHECK in a loop",
    lang: "abap",
    rules: ["ABAP-FIX-006", "ABAP-FIX-024", "ABAP-FIX-025", "ABAP-FIX-027", "ABAP-FIX-028"],
    text: `CLASS zcl_seat_report IMPLEMENTATION.
  METHOD free_seats.
    DATA: lv_free TYPE i, lv_rows TYPE i.
    CLEAR lv_free.
    LOOP AT it_flights INTO DATA(ls_flight).
      CHECK ls_flight-seatsmax > ls_flight-seatsocc.
      DATA(lv_row_free) = ls_flight-seatsmax - ls_flight-seatsocc.
      lv_free = lv_free + lv_row_free.
      lv_rows = lv_rows + 1.
    ENDLOOP.
    CHECK lv_free > 0.
    rv_free = lv_free.
  ENDMETHOD.
ENDCLASS.
`,
  },
  "fix-comments": {
    label: "Comments, pseudo comment",
    lang: "abap",
    rules: ["ABAP-FIX-015", "ABAP-FIX-016", "ABAP-FIX-032", "ABAP-FIX-033", "ABAP-FIX-034"],
    text: `* Shows the name of a carrier.
* The name is fixed text, for the example only.
CLASS zcl_carrier_name DEFINITION FOR TESTING FINAL.
  PUBLIC SECTION.
    METHODS show.
ENDCLASS.

CLASS zcl_carrier_name IMPLEMENTATION.
  METHOD show.
    DATA lv_name(30).
    lv_name = 'Lufthansa'. "#EC NOTEXT
    IF lv_name IS NOT INITIAL.
      WRITE lv_name.
    ENDIF. " IF lv_name IS NOT INITIAL.
  ENDMETHOD.
ENDCLASS.
`,
  },
  "fix-strings": {
    label: "String functions, me->",
    lang: "abap",
    rules: ["ABAP-FIX-040", "ABAP-FIX-041", "ABAP-FIX-042"],
    text: `CLASS zcl_carrier_name DEFINITION.
  PUBLIC SECTION.
    DATA mv_name TYPE string.
    METHODS set_name IMPORTING iv_name TYPE string.
ENDCLASS.

CLASS zcl_carrier_name IMPLEMENTATION.
  METHOD set_name.
    DATA lv_name TYPE string.
    lv_name = iv_name.
    CONDENSE lv_name.
    TRANSLATE lv_name TO UPPER CASE.
    me->mv_name = lv_name.
  ENDMETHOD.
ENDCLASS.
`,
  },
  "fix-unused": {
    label: "Unused data, warnings",
    lang: "abap",
    rules: ["ABAP-FIX-043", "ABAP-FIX-044"],
    text: `CLASS zcl_carrier_price DEFINITION.
  PUBLIC SECTION.
    METHODS get_price
      IMPORTING iv_carrid TYPE s_carr_id
                iv_mode   TYPE c OPTIONAL
      RETURNING VALUE(rv_price) TYPE s_price.
ENDCLASS.

CLASS zcl_carrier_price IMPLEMENTATION.
  METHOD get_price.
    DATA lv_count TYPE i.
    DATA lv_total TYPE s_price.
    CONSTANTS lc_factor TYPE i VALUE 10.
    SELECT SINGLE price FROM sflight WHERE carrid = @iv_carrid INTO @lv_total.
    rv_price = lv_total.
  ENDMETHOD.
ENDCLASS.
`,
  },
  "fix-cds": {
    label: "Nested annotations (CDS)",
    lang: "cds",
    rules: ["CDS-FIX-001"],
    text: `@EndUserText.label: 'Flight price'
@AccessControl.authorizationCheck: #CHECK
@UI.headerInfo.typeName: 'Flight'
@UI.headerInfo.typeNamePlural: 'Flights'
define view entity ZI_FlightPrice as select from sflight {
  @UI.lineItem.position: 10
  @UI.lineItem.importance: #HIGH
  key carrid,
  @UI.lineItem.position: 20
  @UI.lineItem.importance: #MEDIUM
  key connid,
  price
}
`,
  },
};

/** Statements as someone typed them: lower-case keywords, two spaces, one
 * long condition. */
export const LAYOUT_SOURCE = [
  "data lv_count  type i.",
  "if ls_rule-active = abap_true and lv_count = 0 and is_flight-seatsmax > 0.",
  "rv_ok = abap_true.",
  "endif.",
].join("\n");
