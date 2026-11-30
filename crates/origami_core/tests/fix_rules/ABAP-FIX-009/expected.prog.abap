REPORT zfix_009.

CLASS lcl_grid DEFINITION.
  PUBLIC SECTION.
    EVENTS changed EXPORTING VALUE(!ev_p) TYPE i.

    CLASS-EVENTS cleared EXPORTING value(!ev_q) TYPE i.

    " the included forms
    METHODS m
      IMPORTING iv_a  TYPE i
                iv_b  LIKE iv_a OPTIONAL
                !text TYPE string.

    METHODS on_changed FOR EVENT changed OF lcl_grid
      IMPORTING e_row e_column !sender.

    METHODS: a
               IMPORTING iv_a TYPE i,
             b
               IMPORTING iv_b TYPE i
               EXPORTING ev_c TYPE i
               CHANGING  cv_d TYPE i.

    CLASS-METHODS m2
      IMPORTING iv_a ##NEEDED type i.

    CLASS-METHODS get_instance
      IMPORTING io_parent      TYPE REF TO lcl_grid OPTIONAL
      RETURNING VALUE(ro_grid) TYPE REF TO lcl_grid.

    METHODS lower_case
      IMPORTING iv_a TYPE i.

    METHODS commented
      IMPORTING
                " the first parameter
                iv_first  TYPE i
                iv_second TYPE i " the second parameter
                !textid   TYPE i.

    METHODS on_cleared FOR EVENT cleared OF lcl_grid
      IMPORTING e_row e_col " trailing comment of the last
      !sender.

    METHODS on_run FOR EVENT changed OF lcl_grid
      IMPORTING e_one ##NEEDED e_two.

    " forms that stay as written
    METHODS keep_value
      EXPORTING VALUE(!ev_c) TYPE i.

    METHODS keep_reference
      IMPORTING REFERENCE(!iv_c) TYPE i.

    METHODS keep_line
      IMPORTING !table_line TYPE i.

    METHODS keep_names
      IMPORTING !textid TYPE i
                !sender TYPE i
                !text   TYPE string.

    METHODS keep_class_constructor
      IMPORTING !class_constructor TYPE i.

    METHODS !m_x
      IMPORTING iv_a TYPE i.

    METHODS keep_type
      IMPORTING iv_a TYPE !ty_a.

    METHODS keep_raising
      RAISING !cx_error.

    METHODS keep_rap FOR MODIFY
      IMPORTING !it_entities FOR CREATE travel.

    METHODS keep_comment FOR EVENT changed OF lcl_grid
      IMPORTING !e_first " a comment
      !e_second.

    METHODS keep_between FOR EVENT changed OF lcl_grid IMPORTING !e_first
                                                                 " a comment line
                                                                 !e_second.
ENDCLASS.


INTERFACE lif_demo.
  METHODS handle
    IMPORTING iv_event TYPE i
              iv_other TYPE i.
ENDINTERFACE.

FORM do_it USING !pv_a TYPE i.
ENDFORM.
