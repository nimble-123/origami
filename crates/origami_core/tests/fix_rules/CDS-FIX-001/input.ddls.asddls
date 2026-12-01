@ObjectModel.usageType.serviceQuality: #X
@ObjectModel.usageType.sizeCategory: #S
@ObjectModel.usageType.dataClass: #MIXED
@AccessControl.authorizationCheck: #NOT_REQUIRED
@UI: { headerInfo: { typeName: 'Calculation', typeNamePlural: 'Calculations' } }
@A.b.c: 1
@A.b.d: 2
// a comment between two runs: two edits, which meet at the comment
@E.f.g: 'x'
@E.f.h: 'y'
define view entity ZI_Demo
  as select from zdemo_tab
{
      @UI: { lineItem:       [ { position: 20, label: '1st Operand' } ],
             identification: [ { position: 20, label: '1st Operand' } ] }
  key id,

      @Semantics.amount.currencyCode: 'cuky'
      @Semantics.quantity.unitOfMeasure: 'unit'
      @Search.defaultSearchElement: true
      @Search.fuzzinessThreshold: 0.8
      @Search.ranking: #HIGH
      amount,

      @A.b.c: 1
      @A.b.d: 2
      @A.b.e: 3
      @X.y: 4
      @A.b.f: 5
      @A.b.g: 6
      price,

      @<UI.hidden: true
      @<Consumption.filter.hidden: true
      @<Consumption.filter.mandatory: true
      name,

      // kept: the annotations stand apart, the scope holds an unreadable annotation,
      // a comment inside, a repeated name, a name that is a beginning of another
      @ObjectModel.usageType.serviceQuality: #X
      @EndUserText.label: 'Travel'
      @ObjectModel.usageType.sizeCategory: #S
      one,

      @Consumption.valueHelpDefinition: [ { entity.name: 'I_CurrencyStdVH',
                                            entity.element: 'Currency' } ]
      two,

      @X: [ ] @A.b.c: 1 @A.b.d: 2
      three,

      @A.b.c: 1E5 @A.b.d: 2
      four,

      @A.b.c: 1 @A.b.d: 2
      // a comment between the runs
      @E.f.g: 'x' @E.f.h: /* inside */ 'y'
      five,

      @A.b.c: 1 @A.b.d: 2 @a.B.C: 3
      six,

      @A.b.c: 1 @A.b.d: 2 @A.b: 3
      seven
}
