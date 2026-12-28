output "p" {
  value = <<-END-OF_POLICY
    {"a": "END", "b": "$${aws:username}", "c": "%%{x}", "d": "$", "e": "%", "f": "$$", "g": "${"a" == "b" ? "}" : "{"}"}
    END-OF_POLICY x
    END-OF_POLICY
}
output "e" {
  value = <<EOT
EOT
}
output "f" { value = [<<A
x
A
  , <<B
y
B
] }
