REPORT zfix_025.

DATA: gv_a TYPE i, gv_b TYPE string.
CONSTANTS: gc_on TYPE abap_bool VALUE abap_true, gc_off TYPE abap_bool VALUE abap_false.
TYPES: ty_i TYPE i, ty_t TYPE STANDARD TABLE OF ty_i WITH EMPTY KEY.

INTERFACE lif_demo.
  METHODS: read IMPORTING iv_id TYPE i, write.
  EVENTS: changed, deleted.
  DATA: mv_x TYPE i, mv_y TYPE i.
ENDINTERFACE.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    INTERFACES: lif_demo.
    INTERFACES: lif_other, lif_third.
    ALIASES: read FOR lif_demo~read, write FOR lif_demo~write.
    CLASS-DATA: gv_max TYPE i, gv_min TYPE i.
    CLASS-METHODS: create_all, create_one IMPORTING iv_id TYPE i.
    CLASS-EVENTS: ce_one, ce_two.
    DATA: lv_count TYPE i, " counter
          " the result
          lv_text TYPE string.
    METHODS: run IMPORTING iv_year TYPE i
                 RETURNING VALUE(rv_ok) TYPE abap_bool,
             stop.
    DATA: mv_one TYPE i, mv_two TYPE i
          , mv_three TYPE i.
ENDCLASS.

CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    DATA: lv_a TYPE i, lv_b TYPE i, lv_c TYPE i.
    DATA: lv_long TYPE c LENGTH 10, lv_dec(3) TYPE p DECIMALS 2.
    DATA: lv_x TYPE i VALUE 1, lv_y TYPE i VALUE 2.
    STATICS: sv_a TYPE i, sv_b TYPE i.
    FIELD-SYMBOLS: <lv_a> TYPE any, <lv_b> TYPE any.
    TYPES: ty_a TYPE i, ty_b TYPE string.
    CONSTANTS: lc_a TYPE i VALUE 1, lc_b TYPE i VALUE 2.
    DATA: lt_one TYPE STANDARD TABLE OF i WITH EMPTY KEY.
    DATA lv_late TYPE i.
  ENDMETHOD.
ENDCLASS.

" kept: a structure, with other elements or alone
TYPES: BEGIN OF ty_s, a TYPE i, END OF ty_s, tt TYPE STANDARD TABLE OF ty_s WITH EMPTY KEY.
TYPES: BEGIN OF ty_row,
         count TYPE i,
         text TYPE string,
       END OF ty_row.
DATA: BEGIN OF gs_row, a TYPE i, b TYPE i, END OF gs_row.
DATA BEGIN OF gs_other.
DATA: c TYPE i, d TYPE i.
DATA END OF gs_other.
" kept: a pragma at the start of an element, other statements, a pseudo comment
DATA: gv_c TYPE i, ##NEEDED gv_d TYPE i.
CLEAR: gv_a, gv_b.
WRITE: gv_a, gv_b.
PARAMETERS: p_a TYPE i, p_b TYPE i.
SELECT-OPTIONS: s_a FOR gv_a, s_b FOR gv_a.
lv_x = : 1, 2.
DATA: "#EC CHAIN_DECL_USAG
      gv_e TYPE i, gv_f TYPE i.
DATA: gv_g TYPE i.

DEFINE chain_it.
  DATA: &1 TYPE i, &2 TYPE i.
END-OF-DEFINITION.
