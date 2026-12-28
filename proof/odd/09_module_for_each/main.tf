module "net" {
  source   = "./net"
  for_each = toset(["a", "b"])
  name     = each.key
}
module "one" {
  source = "./net"
  count  = 1
  name   = "x${count.index}"
}
output "all" { value = values(module.net)[*].id }
output "m" { value = { for k, n in module.net : k => n.id } }
output "f" { value = one(module.one[*].id) }
output "g" { value = module.net["a"].id }
output "h" { value = module.one.0.id }
output "i" { value = module.one.*.id[0] }
output "j" { value = flatten([for n in module.net : [n.id, n.obj.a]]) }
output "k" { value = module.net.a.id }
