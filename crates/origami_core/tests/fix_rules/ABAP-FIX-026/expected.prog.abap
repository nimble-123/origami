REPORT zfix_026.

TYPES: BEGIN OF ty_list,
         key  TYPE string,
         text TYPE string,
       END OF ty_list.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    DATA mv_a    TYPE i.
    DATA mo_peer TYPE REF TO lcl_demo.

    METHODS run.

    METHODS is_create_granted
      RETURNING VALUE(rv_ok) TYPE abap_bool.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD is_create_granted.
    rv_ok = abap_true.
  ENDMETHOD.

  METHOD run.
    DATA lv_a           TYPE i.
    DATA lv_b           TYPE i.
    DATA lv_c           TYPE i.
    DATA lv_x           TYPE i.
    DATA lv_y           TYPE i.
    DATA ls_list        TYPE ty_list.
    DATA update_granted TYPE abap_bool.
    DATA delete_granted TYPE abap_bool.
    DATA lt_tab         TYPE STANDARD TABLE OF ty_list WITH EMPTY KEY.
    FIELD-SYMBOLS <lf_list>    TYPE ty_list.
    FIELD-SYMBOLS <lf_archtab> TYPE ty_list.

    " rewritten: from right to left
    lv_b = lv_c.
    lv_a = lv_b.
    lv_c = 1.
    lv_b = lv_c.
    lv_a = lv_b.
    <lf_list>-text = <lf_archtab>-text.
    <lf_list>-key  = <lf_list>-text.
    " both rights alike
    delete_granted = is_create_granted( ).
    update_granted = delete_granted.
    mo_peer->mv_a = lv_x + 1.
    me->mv_a = mo_peer->mv_a.
    mv_a = me->mv_a.
    lv_y = lv_y + 1.
    lv_x = lv_y.
    ls_list-text = |text { lv_a }|.
    ls_list-key  = ls_list-text. " the comment after the period stays

    " kept: table expressions, calls, comments inside, a single assignment
    lt_tab[ 1 ]-key = lv_b = 1.
    lv_a = lv_b " the second
    = 1.
    lv_a = lv_b.
    lv_a = xsdbool( lv_b = lv_c ).
    lv_a += lv_b = lv_c.
    lv_a = lv_b = : 1, 2.
    ##NEEDED lv_a = lv_b = lv_c.
    lv_a = lv_b = lv_c ##NEEDED.
    DATA(lv_new) = lv_a = lv_b.
  ENDMETHOD.
ENDCLASS.

DEFINE assign_all.
  &1 = &2 = &3.
END-OF-DEFINITION.
