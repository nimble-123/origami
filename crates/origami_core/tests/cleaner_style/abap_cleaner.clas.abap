CLASS zcl_demo DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS check
      RETURNING VALUE(rv_ok) TYPE abap_bool
      RAISING   cx_salv_msg zcx_demo_error.

    METHODS read_all RETURNING VALUE(rt_all) TYPE ty_all.
ENDCLASS.


CLASS zcl_demo IMPLEMENTATION.
  METHOD check.
    MODIFY ENTITIES OF zi_demo IN LOCAL MODE ENTITY demo UPDATE FIELDS ( status ) WITH VALUE #(
        ( %tky = key-%tky status = 'X' ) ) REPORTED DATA(lt_reported).
    LOOP AT lt_items ASSIGNING FIELD-SYMBOL(<ls_item>) WHERE status = 'A' AND category = 'B' AND amount > 100 AND currency = 'EUR'.
    ENDLOOP.
  ENDMETHOD.
ENDCLASS.
