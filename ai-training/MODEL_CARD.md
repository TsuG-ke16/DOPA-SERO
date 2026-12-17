---
base_model: Qwen/Qwen3.5-4B
library_name: peft
tags:
  - lora
  - japanese
  - desktop-pet
  - adaption-labs
  - autoscientist
  - dopa-vs-sero
license: apache-2.0
---

# DOPA vs SERO — Qwen3.5-4B LoRA

**DOPA vs SERO**（ドパガキ＆セロガキ育成デスクトップペット）向けに、**Adaption Labs AutoScientist** でファインチューニングした日本語キャラクター対話 LoRA アダプタです。

- **Base Model**: `Qwen/Qwen3.5-4B`
- **Training Method**: Instruction SFT (`lora`, `r=16`, `alpha=32`)
- **Dataset**: 1,398 件の 5 段階キャラクター対話データセット（ドパ暴走 / ドパ寄り / まんなか / セロ寄り / セロ極み）
- **Evaluation**: AutoScientist 1イテレーションで **Win Rate 96.15%**（目標 70%）を達成
- **App Repository**: https://github.com/TsuG-ke16/DOPA-SERO

## Usage (PEFT / Transformers)

```python
from peft import PeftModel
from transformers import AutoModelForCausalLM, AutoTokenizer

base = AutoModelForCausalLM.from_pretrained("Qwen/Qwen3.5-4B", device_map="auto")
tokenizer = AutoTokenizer.from_pretrained("Qwen/Qwen3.5-4B")
model = PeftModel.from_pretrained(base, "<your-hf-repo-id>")
```
