REPORT zfix_015.

TYPES ty_code TYPE c LENGTH 4.
TYPES: BEGIN OF ty_row,
         flag   TYPE c LENGTH 1,
         text   TYPE c LENGTH 30,
         num    TYPE n LENGTH 1,
         amount TYPE p LENGTH 8 DECIMALS 0,
         rate   TYPE p LENGTH 5 DECIMALS 2,
         price  TYPE p LENGTH 10 DECIMALS 0,
         mask   TYPE x LENGTH 2,
         id     TYPE i,
       END OF ty_row.

TYPES: BEGIN OF ENUM ty_color,
         red,
         green,
       END OF ENUM ty_color.

CONSTANTS lc_yes   TYPE c LENGTH 1  VALUE 'X'.
CONSTANTS lc_width TYPE i           VALUE 3.
CONSTANTS lc_name  TYPE c LENGTH 10 VALUE 'ORIGAMI'.

DATA gv_flag   TYPE c LENGTH 1.
DATA gv_text   TYPE c LENGTH 30.
DATA gv_num    TYPE n LENGTH 1.
DATA gv_amount TYPE p LENGTH 8 DECIMALS 0.
DATA gv_rate   TYPE p LENGTH 5 DECIMALS 2.
DATA gv_price  TYPE p LENGTH 10 DECIMALS 0.
DATA gv_len    TYPE c LENGTH lc_width.
DATA gv_hex    TYPE x LENGTH 1.
DATA: gv_a TYPE c LENGTH 1,
      gv_b TYPE x LENGTH 3,
      gv_c TYPE i.
DATA: gv_d TYPE c LENGTH 1,
      gv_e TYPE c LENGTH 7, " the seventh
      gv_f TYPE n LENGTH 1.
DATA gv_pragma TYPE c LENGTH 1 ##NEEDED.

CLASS lcl_declarations DEFINITION.
  PUBLIC SECTION.
    CLASS-DATA gv_counter TYPE n LENGTH 1.
    CLASS-DATA gv_letter  TYPE c LENGTH 1.

    DATA mv_label TYPE c LENGTH 20.

    METHODS run.
ENDCLASS.


CLASS lcl_declarations IMPLEMENTATION.
  METHOD run.
    STATICS lv_calls TYPE n LENGTH 1.
    DATA lv_local  TYPE c LENGTH 1.
    DATA lv_amount TYPE p LENGTH 12 DECIMALS 0.

    lv_local = 'A'.
  ENDMETHOD.
ENDCLASS.

" kept: LIKE, OCCURS, wrong lengths, leading zeros, comments inside
DATA gv_like      LIKE gv_flag.
DATA gt_lines(72) OCCURS 0.
DATA gv_int(4)    TYPE i.
DATA gv_jobno(03) TYPE n.
DATA gv_width(5) " width
 TYPE p.
DATA gv_typed     TYPE string.
DATA gv_explicit  TYPE c LENGTH 1.
DATA gv_packed    TYPE p LENGTH 8 DECIMALS 2.
