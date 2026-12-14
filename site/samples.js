// The code the website shows, in one place. The sample class itself is
// site/samples/zcl_flight_check.clas.abap (with its origami.toml); the
// playground's examples are here. Formatted output is never written here:
// the page and site/fill.mjs ask origami for it.

/** line_width in site/samples/origami.toml. */
export const SAMPLE_WIDTH = 72;

/** The hero folds the sample at this width on a phone (under 640px), where 72
 * columns run past the pane. */
export const PHONE_WIDTH = 40;

/** The line of the sample that the "--changed main" card treats as the one
 * changed line: the card shows what `origami --lines 5:5` prints. */
export const CHANGED_LINE = 5;

/** The playground's examples for Format mode; `call` is the one it opens with. */
export const FORMAT_EXAMPLES = {
  call: {
    label: "ABAP class",
    lang: "abap",
    text: `CLASS zcl_flight_check DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS check IMPORTING is_flight TYPE sflight iv_mode TYPE c DEFAULT 'A' iv_strict TYPE abap_bool DEFAULT abap_false RETURNING VALUE(rv_ok) TYPE abap_bool.
ENDCLASS.

CLASS zcl_flight_check IMPLEMENTATION.
  METHOD check.
    DATA(ls_rule) = zcl_flight_rules=>get( iv_carrier = is_flight-carrid iv_connection = is_flight-connid iv_date = sy-datum iv_mode = iv_mode ).
    data lv_count type i. lv_count = lines( ls_rule-exceptions ).
    if ls_rule-active = abap_true and lv_count = 0 and is_flight-seatsmax > is_flight-seatsocc and ( iv_mode <> 'X' or iv_strict = abap_false ).
      rv_ok = abap_true.
    endif.
  ENDMETHOD.
ENDCLASS.
`,
  },
  sql: {
    label: "ABAP SQL",
    lang: "abap",
    text: `REPORT zflights.
SELECT carrid, connid, fldate, price, currency FROM sflight WHERE carrid = @p_carr AND fldate >= @sy-datum ORDER BY fldate INTO TABLE @DATA(lt_flights).
UPDATE zflight_stats SET last_run = @sy-datum, flights = @( lines( lt_flights ) ) WHERE carrid = @p_carr AND connid = @p_conn.
LOOP AT lt_flights INTO DATA(ls_flight) WHERE price > 1000. WRITE: / ls_flight-carrid, ls_flight-connid, ls_flight-price. ENDLOOP.
`,
  },
  cds: {
    label: "CDS view",
    lang: "cds",
    text: `@AbapCatalog.viewEnhancementCategory: [#NONE] @AccessControl.authorizationCheck: #CHECK
@EndUserText.label: 'Flights with price class'
define view entity ZI_FlightPrice as select from sflight association [0..1] to ZI_Carrier as _Carrier on $projection.carrid = _Carrier.carrid {
key carrid, key connid, key fldate,
price, currency,
case when price > 1000 then 'expensive' when price > 500 then 'medium' else 'cheap' end as price_class,
_Carrier
}
`,
  },
};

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
