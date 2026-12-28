variable "list" { type = list(object({ a = string })) }
output "x" { value = var.list }
