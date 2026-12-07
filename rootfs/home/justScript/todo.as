# todo.as — a reactive to-do list.
# Each task is a `Todo` struct. `input draft` and `switch todos[i].done`
# are two-way bound: typing and clicking write straight into the state,
# and the view follows.

struct Todo
    title
    done = false

let draft = ""
let todos = [Todo("Design the VM", true), Todo("Write the parser", true), Todo("Ship justScript")]

fn add_todo()
    if draft != ""
        todos.push(Todo(draft))
        draft = ""

fn delete(index)
    remove(todos, index)

fn open_count()
    let n = 0
    for todo in todos
        if not todo.done
            n += 1
    return n

view
    window "Todo — {open_count()} open" width: 460, height: 560
        header "To-do" description: "{open_count()} open · {len(todos)} total"
        row gap: 8
            input draft placeholder: "Add a task", icon: "list-plus", width: 300
            button "Add" style: "primary", enabled: draft != "" -> add_todo()
        if len(todos) == 0
            empty "All done!" icon: "party-popper", description: "Add a task to get started"
        list
            for i in 0..len(todos)
                switch todos[i].done text: todos[i].title
        if len(todos) > 0
            row gap: 8
                for i in 0..len(todos)
                    if todos[i].done
                        button "{todos[i].title}" icon: "trash-2", style: "danger", tooltip: "Delete" -> delete(i)
