variable "a" { default = "x" }
resource "aws_vpc" "a" {
  cidr_block = "${"${"10.0"}"}.0.0/${8 * 2}"
  tags = {
    Name          = "%{if var.a != ""}${upper("${var.a}-${"in"}")}%{else}none%{endif}"
    "${var.a}key" = "$${not} %%{not} \"q\" \u00e9 }"
    (var.a)       = <<-EOT
      %{~for i, x in ["a", "}"]~}
      ${i}:${x == "}" ? "{" : "\"}"}
      %{~endfor~}
    EOT
  }
}
