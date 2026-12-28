// Proof only: takes the bitcode of a Rust crate that was compiled for this Mac and makes WebAssembly (memory64) of it.
// The product itself is built with the official target wasm32-unknown-unknown. use: retarget in.bc out.o keep1,keep2
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct O *P; typedef int Bool;
extern P LLVMContextCreate(void); extern Bool LLVMCreateMemoryBufferWithContentsOfFile(const char*, P*, char**);
extern Bool LLVMParseBitcodeInContext2(P, P, P*); extern void LLVMSetTarget(P, const char*); extern Bool LLVMGetTargetFromTriple(const char*, P*, char**);
extern void LLVMInitializeWebAssemblyTargetInfo(void), LLVMInitializeWebAssemblyTarget(void), LLVMInitializeWebAssemblyTargetMC(void), LLVMInitializeWebAssemblyAsmPrinter(void);
extern P LLVMCreateTargetMachine(P, const char*, const char*, const char*, int, int, int); extern P LLVMCreateTargetDataLayout(P); extern void LLVMSetModuleDataLayout(P, P);
extern P LLVMGetFirstFunction(P), LLVMGetNextFunction(P); extern void LLVMRemoveStringAttributeAtIndex(P, unsigned, const char*, unsigned);
extern P LLVMCreatePassBuilderOptions(void); extern P LLVMRunPasses(P, const char*, P, P); extern char* LLVMGetErrorMessage(P); extern Bool LLVMTargetMachineEmitToFile(P, P, const char*, int, char**);
extern const char* LLVMGetValueName2(P, size_t*); extern Bool LLVMIsDeclaration(P); extern void LLVMSetLinkage(P, int); extern char* LLVMPrintModuleToString(P);
extern void LLVMPassBuilderOptionsSetLoopVectorization(P, Bool), LLVMPassBuilderOptionsSetSLPVectorization(P, Bool); extern P LLVMGetNamedFunction(P, const char*);
extern Bool LLVMPrintModuleToFile(P, const char*, char**);
int main(int n, char **a) {
  char *e = 0; P c = LLVMContextCreate(), b, m, t; if (LLVMCreateMemoryBufferWithContentsOfFile(a[1], &b, &e)) { puts(e); return 1; }
  if (LLVMParseBitcodeInContext2(c, b, &m)) { puts("cannot read the bitcode"); return 1; }
  LLVMInitializeWebAssemblyTargetInfo(); LLVMInitializeWebAssemblyTarget(); LLVMInitializeWebAssemblyTargetMC(); LLVMInitializeWebAssemblyAsmPrinter();
  const char *tr = "wasm64-unknown-unknown"; if (LLVMGetTargetFromTriple(tr, &t, &e)) { puts(e); return 1; }
  P tm = LLVMCreateTargetMachine(t, tr, "generic", "+bulk-memory,+bulk-memory-opt,+sign-ext,+nontrapping-fptoint,+mutable-globals", 3, 0, 0);
  LLVMSetTarget(m, tr); LLVMSetModuleDataLayout(m, LLVMCreateTargetDataLayout(tm));
  static const char *drop[] = {"target-cpu", "target-features", "probe-stack", "frame-pointer", "tune-cpu", "stack-protector-buffer-size"};
  char keep[4096]; snprintf(keep, sizeof keep, ",%s,", n > 3 ? a[3] : ""); int left = 0;
  for (P f = LLVMGetFirstFunction(m); f; f = LLVMGetNextFunction(f)) {
    for (int i = 0; i < 6; i++) LLVMRemoveStringAttributeAtIndex(f, 0xFFFFFFFF, drop[i], strlen(drop[i]));
    size_t l; const char *s = LLVMGetValueName2(f, &l); if (strncmp(s, "llvm.aarch64", 12) == 0) { printf("needs %s\n", s); left++; }
    if (!LLVMIsDeclaration(f)) { char k[512]; snprintf(k, sizeof k, ",%s,", s); if (!strstr(keep, k)) LLVMSetLinkage(f, 8 /* internal */); }
  }
  P o = LLVMCreatePassBuilderOptions(); LLVMPassBuilderOptionsSetLoopVectorization(o, 0); LLVMPassBuilderOptionsSetSLPVectorization(o, 0);
  P er = LLVMRunPasses(m, "default<O3>", tm, o); if (er) { puts(LLVMGetErrorMessage(er)); return 1; }
  if (n > 4) LLVMPrintModuleToFile(m, a[4], &e);
  if (LLVMTargetMachineEmitToFile(tm, m, a[2], 1, &e)) { puts(e); return 1; }
  printf("%d intrinsics of the Mac before optimising\n", left); return 0;
}
