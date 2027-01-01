workspace "Web shop" {
    model {
        customer = person "Customer" "Buys products online."
        agent = person "Support agent" "Helps customers with orders."

        shop = softwareSystem "Web shop" "Lets customers find, buy and track products." {
            web = container "Storefront" "Shows products and takes orders." "TypeScript, React"
            api = container "Shop API" "Handles baskets, orders and accounts." "Rust, Axum" {
                basket = component "Basket" "Keeps what a customer wants to buy." "Rust module"
                checkout = component "Checkout" "Turns a basket into a paid order." "Rust module"
                orders = component "Order history" "Finds past orders." "Rust module"
            }
            database = container "Database" "Stores products, baskets and orders." "PostgreSQL"
            worker = container "Order worker" "Sends confirmations after payment." "Rust"
        }

        payments = softwareSystem "Payment provider" "Charges cards."
        email = softwareSystem "Email service" "Delivers messages."

        customer -> web "Browses and buys with" "HTTPS"
        agent -> web "Looks up orders with" "HTTPS"
        web -> basket "Changes the basket through" "JSON over HTTPS"
        web -> checkout "Places orders through" "JSON over HTTPS"
        web -> orders "Reads orders from" "JSON over HTTPS"
        basket -> database "Reads and writes" "SQL"
        checkout -> database "Saves orders in" "SQL"
        checkout -> payments "Charges cards with" "HTTPS"
        orders -> database "Reads from" "SQL"
        worker -> database "Polls for paid orders in" "SQL"
        worker -> email "Sends confirmations with" "SMTP"
        email -> customer "Delivers messages to"
    }

    views {
        systemContext shop "Context" {
            include *
            autoLayout tb
            default
        }
        container shop "Containers" {
            include *
            autoLayout tb
        }
        component api "Api" {
            include *
            autoLayout lr
        }
    }
}
