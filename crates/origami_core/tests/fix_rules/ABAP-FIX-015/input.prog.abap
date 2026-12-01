REPORT zfix_015.

TYPES ty_code(4).
TYPES: BEGIN OF ty_row,
         flag,
         text(30),
         num TYPE n,
         amount TYPE p,
         rate(5) TYPE p DECIMALS 2,
         price TYPE p LENGTH 10,
         mask(2) TYPE x,
         id TYPE i,
       END OF ty_row.

TYPES: BEGIN OF ENUM ty_color,
         red,
         green,
       END OF ENUM ty_color.

CONSTANTS lc_yes VALUE 'X'.
CONSTANTS lc_width TYPE i VALUE 3.
CONSTANTS lc_name(10) VALUE 'ORIGAMI'.

DATA gv_flag.
DATA gv_text(30).
DATA gv_num TYPE n.
DATA gv_amount TYPE p.
DATA gv_rate(5) TYPE p DECIMALS 2.
DATA gv_price TYPE p LENGTH 10.
DATA gv_len(lc_width).
DATA gv_hex TYPE x.
DATA: gv_a, gv_b(3) TYPE x, gv_c TYPE i.
DATA: gv_d,
      gv_e(7), " the seventh
      gv_f TYPE n.
DATA gv_pragma ##NEEDED.

CLASS lcl_declarations DEFINITION.
  PUBLIC SECTION.
    CLASS-DATA gv_counter TYPE n.
    CLASS-DATA gv_letter.
    DATA mv_label(20).
    METHODS run.
ENDCLASS.

CLASS lcl_declarations IMPLEMENTATION.
  METHOD run.
    STATICS lv_calls TYPE n.
    DATA lv_local.
    DATA lv_amount TYPE p LENGTH 12.
    lv_local = 'A'.
  ENDMETHOD.
ENDCLASS.

" kept: LIKE, OCCURS, wrong lengths, leading zeros, comments inside
DATA gv_like LIKE gv_flag.
DATA gt_lines(72) OCCURS 0.
DATA gv_int(4) TYPE i.
DATA gv_jobno(03) TYPE n.
DATA gv_width(5) " width
  TYPE p.
DATA gv_typed TYPE string.
DATA gv_explicit TYPE c LENGTH 1.
DATA gv_packed TYPE p LENGTH 8 DECIMALS 2.
