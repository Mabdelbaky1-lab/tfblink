variable "cfg" {
  type = object({ name = string, size = optional(number, 1), more = optional(map(string), {}) })
}
variable "list" { type = list(string) }
variable "tags" {
  type    = map(string)
  default = {}
}
variable "any" { type = any }
variable "sg" { type = object({ id = string, arn = string }) }
output "x" { value = "${var.cfg.name}${var.cfg.size}${var.cfg.more["deep"]}${var.sg.arn}" }
