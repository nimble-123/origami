REPORT zfix_025.

DATA gv_a TYPE i.
DATA gv_b TYPE string.
CONSTANTS gc_on  TYPE abap_bool VALUE abap_true.
CONSTANTS gc_off TYPE abap_bool VALUE abap_false.
TYPES ty_i TYPE i.
TYPES ty_t TYPE STANDARD TABLE OF ty_i WITH EMPTY KEY.

INTERFACE lif_demo.
  METHODS read
    IMPORTING iv_id TYPE i.

  METHODS write.

  EVENTS changed.
  EVENTS deleted.

  DATA mv_x TYPE i.
  DATA mv_y TYPE i.
ENDINTERFACE.


CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    INTERFACES: lif_demo.
    INTERFACES lif_other.
    INTERFACES lif_third.

    ALIASES read  FOR lif_demo~read.
    ALIASES write FOR lif_demo~write.

    CLASS-DATA gv_max TYPE i.
    CLASS-DATA gv_min TYPE i.

    CLASS-METHODS create_all.

    CLASS-METHODS create_one
      IMPORTING iv_id TYPE i.

    CLASS-EVENTS ce_one.
    CLASS-EVENTS ce_two.

    DATA lv_count TYPE i. " counter
    " the result
    DATA lv_text  TYPE string.

    METHODS run
      IMPORTING iv_year      TYPE i
      RETURNING VALUE(rv_ok) TYPE abap_bool.

    METHODS stop.

    DATA mv_one   TYPE i.
    DATA mv_two   TYPE i.
    DATA mv_three TYPE i.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    DATA lv_a      TYPE i.
    DATA lv_b      TYPE i.
    DATA lv_c      TYPE i.
    DATA lv_long   TYPE c LENGTH 10.
    DATA lv_dec(3) TYPE p DECIMALS 2.
    DATA lv_x      TYPE i VALUE 1.
    DATA lv_y      TYPE i VALUE 2.
    STATICS sv_a TYPE i.
    STATICS sv_b TYPE i.
    FIELD-SYMBOLS <lv_a> TYPE any.
    FIELD-SYMBOLS <lv_b> TYPE any.
    TYPES ty_a TYPE i.
    TYPES ty_b TYPE string.
    CONSTANTS lc_a TYPE i VALUE 1.
    CONSTANTS lc_b TYPE i VALUE 2.
    DATA: lt_one TYPE STANDARD TABLE OF i WITH EMPTY KEY.
    DATA lv_late TYPE i.
  ENDMETHOD.
ENDCLASS.

" kept: a structure, with other elements or alone
TYPES: BEGIN OF ty_s,
         a TYPE i,
       END OF ty_s,
       tt TYPE STANDARD TABLE OF ty_s WITH EMPTY KEY.
TYPES: BEGIN OF ty_row,
         count TYPE i,
         text  TYPE string,
       END OF ty_row.
DATA: BEGIN OF gs_row,
        a TYPE i,
        b TYPE i,
      END OF gs_row.
DATA BEGIN OF gs_other.
  DATA: c TYPE i,
        d TYPE i.
DATA END OF gs_other.
" kept: a pragma at the start of an element, other statements, a pseudo comment
DATA: gv_c TYPE i, ##NEEDED gv_d TYPE i.
CLEAR: gv_a,
       gv_b.
WRITE: gv_a, gv_b.
PARAMETERS: p_a TYPE i,
            p_b TYPE i.
SELECT-OPTIONS: s_a FOR gv_a,
                s_b FOR gv_a.
lv_x = : 1, 2.
DATA: "#EC CHAIN_DECL_USAG
gv_e TYPE i,
gv_f TYPE i.
DATA: gv_g TYPE i.

DEFINE chain_it.
  DATA: &1 TYPE i, &2 TYPE i.
END-OF-DEFINITION.
