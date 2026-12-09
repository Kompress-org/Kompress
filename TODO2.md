Short version:

  - KeepsCurrency wraps SUM, and you had to copy every SUM method into it by hand.
  - Today all of them are copied, so it's correct.
  - If a future DataFusion update adds a new method, your wrapper won't have it. Rust then quietly uses a generic
    version instead of SUM's own, with no compile error.
  - So after a DataFusion upgrade, check whether the trait gained new methods.

  The suggested comment is just a reminder to do that check.

✻ Cooked for 2s · done 15:25

❯ i dont even understand what is the issue, like we have many traits, how did that happen?

● The trouble isn't traits in general. It's that this one is a wrapper around someone else's code.

  Why the wrapper exists:
  - You want SUM(amount) to stay EUR money.
  - DataFusion's SUM drops the currency label, and you can't edit DataFusion's code.
  - So the code makes its own SUM (KeepsCurrency) that holds the real one inside. It changes one method (return_field,
    which adds the currency) and passes every other method through to the real SUM.

  Why that's unusual:
  Your other traits are your own code implementing a trait from scratch. Here you're copying another type's behaviour
  method by method. That only stays correct while the list of methods doesn't change, and DataFusion owns that list.

  The only risk:
  If DataFusion adds a method later, the wrapper won't pass it through, and nothing warns you.

  It works correctly today. It's just something to check when you upgrade DataFusion.

✻ Churned for 5s · done 15:26

❯ oh, we are handrolling things, thats the issue, instead of using the real functions, we are wrapping it, now i get
  it

● Close. One detail: the actual math is still DataFusion's real SUM. The only hand-written part is the layer that
  passes each call through to it. That layer is the part that can go stale.

  There is a way to avoid the wrapper. Leave SUM/MIN/MAX as they are, and after the query is planned, walk the plan to
  see where each result column comes from. If it's a money column, or SUM/MIN/MAX of one, it gets that column's
  currency. That's the same check reject_mixed_currency_unions already does for unions, so it fits the existing code.
  It removes KeepsCurrency and the register_currency_keeping_aggregates step.

  The trade-off is that the plan walk becomes the code that decides which operations keep the currency, and it has to
  handle aliases, subqueries and joins itself. Your existing tests would show whether it does.

  I'd recommend switching, since it means no hand-rolled copy of DataFusion's functions. Do you want me to do it?

✻ Cogitated for 5s · done 15:28

※ recap: You're reviewing the staged change that makes analytics results return money with its currency, and we just
  discussed replacing the hand-written SUM/MIN/MAX wrapper with a check on the query plan. Next step: tell me whether
  to make that switch. (disable recaps in /config)

❯ is the analytics slot 5 where floats were, is it already occupied with the decimal type for numbers?

● Bash(sed -n '/^message AnalyticsValue/,/^}/p' common/proto/analytics.proto)
  ⎿  message AnalyticsValue {
       oneof kind {
         google.protobuf.NullValue null_value = 1;
     … +9 lines (ctrl+o to expand)
  ⎿  Allowed by auto mode classifier

● No, slot 5 is empty. Nothing has replaced it. There's also no decimal type at all yet: plain decimal numbers still
  go out as string_value (6), the same as text.
  The current AnalyticsValue:

  null_value   = 1
  bool_value   = 2
  int64_value  = 3
  uint64_value = 4
               (5 is free)
  string_value = 6
  bytes_value  = 7
  money_value  = 8

  If you add a decimal type, it can go into 5, since you update all clients together:

  // A plain number with decimals, written out exactly.
  string decimal_value = 5;

  That's the missing piece from point 3 earlier. It would also need changes on the server side (decimal_kind's None
  branch) and in the two clients, kompress-app and the web loader.
