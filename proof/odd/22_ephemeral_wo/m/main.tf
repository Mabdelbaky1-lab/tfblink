variable "tok" {
  type      = string
  ephemeral = true
  nullable  = false
  sensitive = true
}
output "o" {
  value     = var.tok
  ephemeral = true
}
