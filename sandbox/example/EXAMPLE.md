# Guided example

Paste this to the agent:

> Read EXAMPLE.md and build what it asks for.

## What to build

In the `USER` namespace of the sandbox IRIS:

1. A persistent class `Demo.Sale` with properties `Region` (string), `Quantity` (integer) and `UnitPrice` (numeric,
   two decimals).
2. A class method `Demo.Sale.Load()` that deletes all rows and stores exactly these:

   | Region | Quantity | UnitPrice |
   | ------ | -------- | --------- |
   | East   | 3        | 19.50     |
   | West   | 5        | 4.20      |
   | East   | 10       | 2.75      |
   | North  | 1        | 129.00    |
   | East   | 4        | 12.30     |
   | West   | 2        | 64.75     |

3. A class method `Demo.Sale.Total(region)` that returns the sum of quantity times unit price for that region.
4. A unit test `Demo.Test.Sale` that loads the data and checks `Total("East")`.

Run the loader and the test, then report what `Total("East")` returns. Work the expected value out from the table
above before you run anything.
