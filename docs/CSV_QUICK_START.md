# Quick Start Guide - CSV Import/Export

## For End Users

### Exporting a QCM to CSV

1. Go to the Admin panel
2. Navigate to the Exams list
3. Click the **"Exporter"** button next to the exam you want to export
4. In the modal that appears, select **"CSV"** as the format
5. Click **"Télécharger"**
6. The CSV file will download to your computer

You can now open this file in Excel, Google Sheets, or any spreadsheet application to edit the questions.

### Importing a QCM from CSV

1. Go to the Admin panel
2. Navigate to the Import page
3. Either:
   - Drag and drop your CSV file into the dropzone, or
   - Click the dropzone to select a file from your computer
4. Review the preview of questions detected
5. Fill in the required metadata:
   - **Titre** (Title): Name of your exam
   - **Durée** (Duration): Time in minutes
   - Optional: Description and Mode
6. Click **"Confirmer l'import"**
7. Wait for the success message
8. You'll be redirected to edit the newly created exam

### Creating a CSV from Scratch

1. Download the template file from: `public/static/templates/qcm_template.csv`
2. Open it in Excel or Google Sheets
3. Keep the header row as-is
4. Add your questions following the examples
5. Save as CSV (UTF-8 encoding)
6. Import using the steps above

## CSV Format Quick Reference

### Required Columns

| Column | Description | Example |
|--------|-------------|---------|
| question_id | Unique ID (auto-generated on import) | q1 |
| qtype | Question type | SCQ, MCQ, or TF |
| stem | The question text | "What is 2+2?" |
| choice_a | First choice | "4" |
| choice_b | Second choice | "3" |
| correct_answer | The correct answer(s) | A or A,C,E or TRUE |

### Question Types

**SCQ (Single Choice Question)**
- Use when there's only ONE correct answer
- correct_answer: Single letter (A, B, C, D, or E)
- Example: `A`

**MCQ (Multiple Choice Question)**
- Use when there are MULTIPLE correct answers
- correct_answer: Comma-separated letters
- Example: `A,C,E`

**TF (True/False)**
- Use for yes/no or true/false questions
- correct_answer: TRUE or FALSE
- You can also use: T, F, 1, 0
- Example: `TRUE`

### Optional Columns

- **explanation**: Explanation of the correct answer
- **tags**: Categories for the question (separated by semicolons: `math;algebra`)
- **weight_milli**: Weight of the question in thousandths (default: 1000)

## Common Issues and Solutions

### Issue: "Invalid qtype"
**Solution:** Make sure qtype is exactly `SCQ`, `MCQ`, or `TF` (all caps)

### Issue: "SCQ answer must be a single letter"
**Solution:** For SCQ questions, correct_answer should be just one letter: `A`, not `A,B`

### Issue: "MCQ answer cannot be empty"
**Solution:** For MCQ questions, you must specify at least one correct answer

### Issue: "References non-existent choice"
**Solution:** If you specify answer `C`, make sure choice_c has a value

### Issue: Accented characters display incorrectly
**Solution:** Save your CSV file with UTF-8 encoding
- In Excel: Save As → CSV UTF-8 (Comma delimited)
- In Google Sheets: Download → CSV (.csv, current sheet)
- In LibreOffice: Save As → Text CSV → UTF-8 encoding

### Issue: Commas in question text break parsing
**Solution:** Surround the text with double quotes: `"What is 2+2, and why?"`

## Tips for Best Results

1. **Start small**: Test with 2-3 questions first
2. **Use the template**: Download and modify the provided template
3. **Check encoding**: Always save as UTF-8
4. **Validate choices**: Make sure every answer letter has a corresponding choice
5. **Keep it simple**: Don't use formulas or formatting in your spreadsheet
6. **Preview before import**: Always review the preview before confirming

## Example Questions

### Simple SCQ Question
```csv
q1,SCQ,"What is the capital of France?","Paris","London","Berlin","Madrid","","A","Paris has been the capital since the Middle Ages.","geography",1000
```

### MCQ with Multiple Correct Answers
```csv
q2,MCQ,"Which are European countries?","France","Japan","Germany","Brazil","Italy","A,C,E","France, Germany, and Italy are in Europe.","geography",1000
```

### True/False Question
```csv
q3,TF,"The sun is a star","True","False","","","","TRUE","The sun is a yellow dwarf star.","astronomy;science",1000
```

## Need Help?

- Check the full documentation: `docs/IMPORT_EXPORT.md`
- Look at the template: `public/static/templates/qcm_template.csv`
- Contact support if you encounter issues

## Advanced: Bulk Editing

One powerful use of CSV export/import is bulk editing:

1. Export your existing exam to CSV
2. Open in Excel/Sheets
3. Use spreadsheet features to:
   - Find and replace text across all questions
   - Add tags to multiple questions at once
   - Adjust weights systematically
   - Duplicate and modify similar questions
4. Save and re-import

This is much faster than editing each question individually in the web interface!
