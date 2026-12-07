# Counter — the canonical reactive justScript app.
# `view` is re-evaluated after every event; state lives in plain globals.

let count = 0
let step = 1

fn add(n)
    count += n

fn set_step(n)
    step = n

fn parity()
    if count % 2 == 0
        return "even"
    return "odd"

print("counter starting")

view
    window "Counter" width: 380, height: 400, align: "center"
        card padding: 24, gap: 12, align: "center"
            metric "{count}" text: "Count", description: "an {parity()} number"
            row gap: 8
                button "{step}" icon: "minus" -> add(-step)
                button "{step}" icon: "plus", style: "primary" -> add(step)
        section "Step"
        group direction: "row"
            button "1" selected: step == 1 -> set_step(1)
            button "10" selected: step == 10 -> set_step(10)
        if count != 0
            button "Reset" icon: "rotate-ccw" -> add(-count)
