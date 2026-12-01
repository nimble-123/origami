REPORT zfix_023.

" rewritten: the empty sections after the used one
CLASS lcl_reader DEFINITION FINAL.
  PUBLIC SECTION.
    METHODS read.
  PROTECTED SECTION.
  PRIVATE SECTION.
ENDCLASS.

" the empty section in front of a used one
CLASS ltcl_reader DEFINITION FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.
  PUBLIC SECTION.
  PRIVATE SECTION.
    METHODS read FOR TESTING.
ENDCLASS.

" two empty sections in a row
CLASS lcl_rows DEFINITION.
  PUBLIC SECTION.
  PROTECTED SECTION.
  PRIVATE SECTION.
    DATA mv_x TYPE i.
ENDCLASS.

" a global class that is final
CLASS zcl_reader DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS read.
  PROTECTED SECTION.
  PRIVATE SECTION.
ENDCLASS.

" kept: an empty class
CLASS lcl_empty DEFINITION.
  PUBLIC SECTION.
  PROTECTED SECTION.
  PRIVATE SECTION.
ENDCLASS.

" kept: a global class that is not final
CLASS zcl_base DEFINITION PUBLIC CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS run.
  PROTECTED SECTION.
  PRIVATE SECTION.
ENDCLASS.

" kept: a global class that inherits
CLASS zcl_child DEFINITION PUBLIC FINAL INHERITING FROM zcl_base CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS run REDEFINITION.
  PRIVATE SECTION.
ENDCLASS.

" kept: a comment in the section; the empty one behind it is removed
CLASS lcl_c DEFINITION.
  PUBLIC SECTION.
    METHODS run.
  PROTECTED SECTION.
    " nothing here yet
  PRIVATE SECTION.
ENDCLASS.

" kept: a comment behind the section
CLASS lcl_d DEFINITION.
  PUBLIC SECTION.
    METHODS run.
  PROTECTED SECTION. " for subclasses
  PRIVATE SECTION.
    DATA mv_y TYPE i.
ENDCLASS.

" kept: a pragma, a statement in the section
CLASS lcl_e DEFINITION.
  PUBLIC SECTION.
    METHODS run.
  PROTECTED SECTION ##NEEDED.
  PRIVATE SECTION.
    DATA mv_z TYPE i.
ENDCLASS.

CLASS lcl_reader IMPLEMENTATION.
  METHOD read.
  ENDMETHOD.
ENDCLASS.

DEFINE sections.
  PROTECTED SECTION.
  PRIVATE SECTION.
END-OF-DEFINITION.
